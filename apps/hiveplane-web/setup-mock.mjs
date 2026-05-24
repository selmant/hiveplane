import fs from 'fs';
import { register } from 'node:module';

// Create a hook to mock out .css imports
const code = `
export async function load(url, context, defaultLoad) {
  if (url.endsWith('.css')) {
    return {
      format: 'module',
      source: 'export default new Proxy({}, { get: function(target, key) { return key; } });',
      shortCircuit: true
    };
  }
  return defaultLoad(url, context, defaultLoad);
}
`;
fs.writeFileSync('mock-css.mjs', code);
