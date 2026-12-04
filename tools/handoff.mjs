#!/usr/bin/env node
// HANDOFF.md automation for viOS project
// Usage: node tools/handoff.mjs [update|backup|load]

import fs from 'node:fs';
import path from 'node:path';

const PROJECT_ROOT = path.resolve(import.meta.dirname, '..');
const HANDOFF_PATH = path.join(PROJECT_ROOT, 'HANDOFF.md');

function updateTimestamp() {
  const content = fs.readFileSync(HANDOFF_PATH, 'utf-8');
  const now = new Date().toLocaleString();
  const updated = content.replace(
    /Last updated: .*? local time/,
    `Last updated: ${now} local time`
  );
  fs.writeFileSync(HANDOFF_PATH, updated, 'utf-8');
  console.log(`Updated timestamp in HANDOFF.md`);
}

function backupTranscript() {
  // In a real hook, this would copy the session transcript
  // For now, just note the action
  const backupDir = path.join(PROJECT_ROOT, '.transcript-backups');
  if (!fs.existsSync(backupDir)) fs.mkdirSync(backupDir, { recursive: true });
  const timestamp = new Date().toISOString().replace(/[:.]/g, '-');
  const backupPath = path.join(backupDir, `transcript-${timestamp}.md`);
  fs.writeFileSync(backupPath, `# Transcript backup at ${new Date().toLocaleString()}\n\n(Actual transcript backup not yet implemented - session not running in this context)\n`, 'utf-8');
  console.log(`Transcript backup noted at ${backupPath}`);
}

function loadHandoff() {
  if (fs.existsSync(HANDOFF_PATH)) {
    console.log(fs.readFileSync(HANDOFF_PATH, 'utf-8'));
  } else {
    console.log('HANDOFF.md not found');
    process.exit(1);
  }
}

const action = process.argv[2];

switch (action) {
  case 'update':
    updateTimestamp();
    break;
  case 'backup':
    backupTranscript();
    break;
  case 'load':
    loadHandoff();
    break;
  default:
    console.error(`Usage: node tools/handoff.mjs [update|backup|load]`);
    process.exit(1);
}