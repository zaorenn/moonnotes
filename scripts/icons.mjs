// MoonNotes' icons where Quiet had Nucleo ones (commercial, not MIT, not ours to pass on): the Lucide icon of the same
// meaning (ISC, assets/icons/LICENSE-lucide), or one MoonNotes draws itself (MIT) where Nucleo's was filled.
// Lucide draws on 24 units with a 2-unit stroke, Nucleo on 18 with 1.5: the same weight at any size.
// node scripts/icons.mjs <folder of Lucide SVGs, e.g. gpui-kit-assets-1.0.0/assets/icons> <list of the left-out files>
import { readFileSync, writeFileSync, copyFileSync } from 'node:fs';
const [lucide, listFile] = process.argv.slice(2);
const other = {
  'ask-agent': 'send', button: 'rectangle-horizontal', 'col-insert-left': 'between-vertical-start', 'col-insert-right': 'between-vertical-end',
  comment: 'message-square-text', 'row-insert-above': 'between-horizontal-start', 'row-insert-below': 'between-horizontal-end', todo: 'square-check',
  'arrow-redo': 'redo-2', 'arrow-undo': 'undo-2', batch: 'list-checks', bin: 'trash', 'circle-question': 'circle-question-mark', 'cloud-slash': 'cloud-off',
  divider: 'minus', doc: 'file-text', export: 'file-output', 'eye-open': 'eye', 'image-broken': 'image-off', 'indent-decrease': 'list-indent-decrease',
  'indent-increase': 'list-indent-increase', 'info-mark': 'info', 'layer-front': 'bring-to-front', 'page-width': 'move-horizontal', restore: 'rotate-ccw',
  'search-clear': 'circle-x', 'settings-gear': 'settings', 'shape-circle': 'circle', 'shape-line': 'slash', 'shape-square': 'square', sidebar: 'panel-left',
  'sort-down': 'arrow-down-1-0', 'table-import': 'sheet', 'todo-check': 'check', 'view-grid': 'layout-grid', 'view-list': 'list',
  'view-settings': 'sliders-horizontal', whiteboard: 'shapes',
};
const A = 'xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"';
const own = {
  'circle-filled': `<svg ${A} fill="currentColor"><circle cx="12" cy="12" r="9.5"/></svg>`,
  'pin-filled': `<svg ${A} fill="currentColor" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 17v5" fill="none"/><path d="M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z"/></svg>`,
  'tree-triangle': `<svg ${A} fill="currentColor"><path d="M9 6.2v11.6a1.2 1.2 0 0 0 1.92.96l7.2-5.8a1.2 1.2 0 0 0 0-1.92l-7.2-5.8A1.2 1.2 0 0 0 9 6.2z"/></svg>`,
  'doc-md': `<svg ${A} fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M6 22a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.704.706l3.588 3.588A2.4 2.4 0 0 1 20 8v12a2 2 0 0 1-2 2z"/><path d="M14 2v5a1 1 0 0 0 1 1h5"/><path d="M7.5 18v-5l2 2.6 2-2.6v5M14 13h.9c1.5 0 2.4.9 2.4 2.5S16.4 18 14.9 18H14z" stroke-width="1.6"/></svg>`,
};
let n = 0;
for (const path of readFileSync(listFile, 'utf8').split(/\r?\n/).filter(p => p.endsWith('.svg'))) {
  const name = path.split('/').pop().replace(/\.svg$/, '');
  if (own[name]) writeFileSync(path, `<!-- MoonNotes' own (MIT): ${name}. -->\n${own[name]}\n`);
  else {
    const from = other[name] ?? name;
    const svg = readFileSync(`${lucide}/${from}.svg`, 'utf8').trim();
    writeFileSync(path, `<!-- Lucide (ISC, see LICENSE-lucide): ${from}. -->\n${svg}\n`);
  }
  n++;
}
copyFileSync(`${lucide}/../../LICENSE-LUCIDE`, 'assets/icons/LICENSE-lucide');
console.log(`${n} icons`);
