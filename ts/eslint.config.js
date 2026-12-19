// ESLint's rules for the package: TypeScript's recommended rules, and tetera2's web app's own.
// Prettier owns the layout, so its clashing rules are off.

import js from '@eslint/js'
import prettier from 'eslint-config-prettier'
import { defineConfig, globalIgnores } from 'eslint/config'
import tseslint from 'typescript-eslint'

export default defineConfig([
  globalIgnores(['dist/', 'coverage/']),
  js.configs.recommended,
  tseslint.configs.recommended,
  {
    files: ['**/*.{js,ts}'],
    languageOptions: { ecmaVersion: 2023, sourceType: 'module' },
    rules: {
      eqeqeq: 'error',
      'no-console': 'error',
      // TypeScript knows what's defined; ESLint's own check doesn't know the platforms' types.
      'no-undef': 'off',
    },
  },
  {
    // The package runs in the page and in workers, not only under Node.
    files: ['src/**/*.ts'],
    rules: {
      'no-restricted-imports': [
        'error',
        {
          patterns: [
            { group: ['node:*'], message: 'The package runs in the page: no Node in src/.' },
          ],
        },
      ],
    },
  },
  prettier,
])
