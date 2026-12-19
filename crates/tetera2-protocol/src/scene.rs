//! What a change says: the entities of the document or the scene, and what happened to them
//! (`docs/protocol.md`, Changes and Entities). JSON, read and written with serde.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{EntityId, Handle, Version};

/// Where an entity is: a 4 × 4 matrix of `f64`, column by column.
pub type Transform = [f64; 16];

/// An entity's data, as handles by name, such as `mesh`. The names are its kind's.
pub type Data = BTreeMap<String, Handle>;

/// An entity of the document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entity {
    /// Its id.
    pub id: EntityId,
    /// What it is, such as `mesh`: any text. A client passes over the kinds it doesn't know.
    pub kind: String,
    /// Where it is.
    pub transform: Transform,
    /// How it looks.
    pub material: Material,
    /// Its data's handles.
    pub data: Data,
}

/// How an entity looks. The renderer clamps a value past 0 to 1.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Material {
    /// Red, green and blue in sRGB, from 0 to 1.
    pub color: [f64; 3],
    /// From 0, transparent, to 1, opaque.
    pub opacity: f64,
}

/// What one command did to a topic, at the version it made.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Change {
    /// The version the command made.
    pub version: Version,
    /// The session that sent the command.
    pub session: String,
    /// The command's id, which flows into its jobs, changes and data.
    pub command: String,
    /// What happened to the entities, in order.
    pub operations: Vec<Operation>,
}

/// What happened to one entity. Its `op` names it, and a reader refuses one it doesn't know.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "kebab-case")]
pub enum Operation {
    /// An entity, whole, joined the topic.
    EntityAdded {
        /// The entity.
        entity: Entity,
    },
    /// An entity left it.
    EntityRemoved {
        /// The entity's id.
        id: EntityId,
    },
    /// An entity moved.
    TransformChanged {
        /// The entity's id.
        id: EntityId,
        /// Where it is now.
        transform: Transform,
    },
    /// An entity's material changed.
    MaterialChanged {
        /// The entity's id.
        id: EntityId,
        /// Its material now.
        material: Material,
    },
    /// An entity's data changed.
    DataChanged {
        /// The entity's id.
        id: EntityId,
        /// All its data's handles now.
        data: Data,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const IDENTITY: Transform = [
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ];

    #[test]
    fn an_operation_is_tagged_by_its_op() {
        let removed = Operation::EntityRemoved {
            id: EntityId::new(7).unwrap(),
        };
        let json = json!({ "op": "entity-removed", "id": 7 });
        assert_eq!(serde_json::to_value(&removed).unwrap(), json);
        assert_eq!(serde_json::from_value::<Operation>(json).unwrap(), removed);
    }

    #[test]
    fn a_change_survives_json() {
        let handle = "00".repeat(32).parse().unwrap();
        let entity = Entity {
            id: EntityId::new(7).unwrap(),
            kind: "mesh".into(),
            transform: IDENTITY,
            material: Material {
                color: [0.8, 0.5, 0.25],
                opacity: 1.0,
            },
            data: Data::from([("mesh".into(), handle)]),
        };
        let change = Change {
            version: Version::new(42).unwrap(),
            session: "s1".into(),
            command: "c1".into(),
            operations: vec![
                Operation::EntityAdded {
                    entity: entity.clone(),
                },
                Operation::TransformChanged {
                    id: entity.id,
                    transform: IDENTITY,
                },
                Operation::MaterialChanged {
                    id: entity.id,
                    material: entity.material.clone(),
                },
                Operation::DataChanged {
                    id: entity.id,
                    data: Data::new(),
                },
                Operation::EntityRemoved { id: entity.id },
            ],
        };
        let text = serde_json::to_string(&change).unwrap();
        assert_eq!(serde_json::from_str::<Change>(&text).unwrap(), change);
    }

    #[test]
    fn floats_are_read_exactly() {
        // serde_json misreads each of these without its `float_roundtrip` feature: the nearest
        // f64 is `str::parse`'s, as JavaScript's.
        let texts = [
            "1.0715660391465826e-75",
            "-1.81996730402717e-179",
            "-1.603964615428183e+143",
            "-9.643915712060552e-234",
            "1.5860846119992697e-265",
        ];
        let json = format!("[{}, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]", texts.join(", "));
        let transform: Transform = serde_json::from_str(&json).unwrap();
        for (read, text) in transform.iter().zip(texts) {
            assert_eq!(
                read.to_bits(),
                text.parse::<f64>().unwrap().to_bits(),
                "{text}"
            );
        }
    }

    #[test]
    fn an_unknown_op_is_refused_and_an_unknown_field_passed_over() {
        let renamed = json!({ "op": "entity-renamed", "id": 7, "name": "a" });
        assert!(serde_json::from_value::<Operation>(renamed).is_err());
        let newer = json!({ "op": "entity-removed", "id": 7, "reason": "deleted" });
        assert_eq!(
            serde_json::from_value::<Operation>(newer).unwrap(),
            Operation::EntityRemoved {
                id: EntityId::new(7).unwrap()
            }
        );
    }
}
