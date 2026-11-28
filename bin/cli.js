#!/usr/bin/env node
/**
 * sofuu-ui CLI — add components or effects directly into your local project.
 * Usage:
 *   npx sofuu-ui add card button aurora
 *   npx sofuu-ui list
 */

import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const rootDir = path.resolve(__dirname, '..');

const args = process.argv.slice(2);
const command = args[0] || 'help';

const COMPONENT_REGISTRY = ['card', 'button', 'dialog', 'controls'];
const EFFECT_REGISTRY = ['aurora', 'shimmer', 'border_beam', 'touch_ripple'];

if (command === 'list') {
  console.log('\n📦 Available Components in sofuu-ui:');
  COMPONENT_REGISTRY.forEach(c => console.log(`   - ${c}`));
  console.log('\n✨ Available Effects in sofuu-ui:');
  EFFECT_REGISTRY.forEach(e => console.log(`   - ${e}`));
  console.log('\nRun: npx sofuu-ui add <name...>\n');
  process.exit(0);
}

if (command === 'add') {
  const targets = args.slice(1);
  if (targets.length === 0) {
    console.error('Error: Specify at least one component or effect to add. E.g. `sofuu-ui add card button`');
    process.exit(1);
  }

  const outDir = path.resolve(process.cwd(), 'ui');
  fs.mkdirSync(path.join(outDir, 'components'), { recursive: true });
  fs.mkdirSync(path.join(outDir, 'effects'), { recursive: true });
  fs.mkdirSync(path.join(outDir, 'tokens'), { recursive: true });

  // Always copy tokens dependency
  const tokenSrc = path.join(rootDir, 'tokens', 'index.js');
  fs.copyFileSync(tokenSrc, path.join(outDir, 'tokens', 'index.js'));

  for (const name of targets) {
    if (COMPONENT_REGISTRY.includes(name)) {
      const src = path.join(rootDir, 'components', `${name}.js`);
      const dest = path.join(outDir, 'components', `${name}.js`);
      fs.copyFileSync(src, dest);
      console.log(`✓ Added component: ui/components/${name}.js`);
    } else if (EFFECT_REGISTRY.includes(name)) {
      const src = path.join(rootDir, 'effects', `${name}.js`);
      const dest = path.join(outDir, 'effects', `${name}.js`);
      fs.copyFileSync(src, dest);
      console.log(`✓ Added effect: ui/effects/${name}.js`);
    } else {
      console.warn(`! Unknown component or effect: "${name}" (run \`sofuu-ui list\` to see available items)`);
    }
  }

  console.log(`\n🎉 Components copied to ./ui/ successfully.`);
  process.exit(0);
}

console.log(`
sofuu-ui CLI

Commands:
  sofuu-ui add <name...>   Copy component(s) or effect(s) directly into ./ui/
  sofuu-ui list            List all available components and effects
  sofuu-ui help            Show this help message
`);
