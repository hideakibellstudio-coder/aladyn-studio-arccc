/**
 * ARCcC Pillar 4 - MCP Practical Vision Autonomous Runner
 * Section 17.2: Headless CLI executor for dynamic practical flows and User Profile simulations.
 * Can be run directly via: npx tsx src/mcp-practical-vision/runner.ts (or npm run mcp:audit).
 */

import { EngineBridgeClient } from '../bridge';
import {
  PracticalSimulationCommand,
  discoverSimulatableModules,
  mcpExecutePracticalFlow,
} from './index';

async function main(): Promise<void> {
  console.log('================================================================');
  console.log('       ARCcC v1.3.0 - PILLAR 4: MCP PRACTICAL VISION RUNNER      ');
  console.log('================================================================\n');

  const modules = discoverSimulatableModules();
  console.log(`[DISCOVERY] Discovered ${modules.length} registered ARCcC modules across 5 pillars.\n`);

  const bridge = new EngineBridgeClient(1024, 768, false, true);

  const flows: { command: PracticalSimulationCommand; title: string }[] = [
    {
      command: 'simulate-120-sample-spiral-stroke',
      title: 'Micro-Flow 1: G-Pen 120-Sample Spiral Stroke',
    },
    {
      command: 'simulate-symmetry-mandala',
      title: 'Micro-Flow 2: HB Pencil 6-Axis Radial Symmetry Mandala',
    },
    {
      command: 'simulate-wet-oil-blend',
      title: 'Micro-Flow 3: Oil Impasto Wet Color Mixing',
    },
    {
      command: 'profile-beginner-sketch-and-fill',
      title: 'User Profile 1: Beginner Artist (Sketch, Undo, Esc Cancel, Selection Fill)',
    },
    {
      command: 'profile-illustrator-layers-clipping-wysiwyg',
      title: 'User Profile 2: Digital Illustrator (Multiply 55% WYSIWYG, Sparse Merge)',
    },
    {
      command: 'profile-pro-painter-viewport-icc-io',
      title: 'User Profile 3: Pro Painter (Rotated/Flipped Viewport, P3 ICC, .lumen IO)',
    },
    {
      command: 'profile-desktop-user-edge-cases',
      title: 'User Profile 4: Desktop UX, Error Resilience & Edge Cases',
    },
    {
      command: 'profile-stylus-artist-calibration-and-curves',
      title: 'User Profile 5: Stylus Artist (Hardware Pen Calibration & 2D Bezier LUT Curves)',
    },
    {
      command: 'profile-developer-backend-contracts-audit',
      title: 'Developer Profile: Full Backend Contracts, Parameter Liveness & Active Mathematics Audit',
    },
  ];

  let totalGates = 0;
  let passedGates = 0;
  let failedGates = 0;

  for (const flow of flows) {
    console.log(`----------------------------------------------------------------`);
    console.log(`>>> EXECUTING: ${flow.title}`);
    console.log(`    Command: ${flow.command}`);

    // Reset document for clean isolation between profile runs if needed
    if (flow.command.startsWith('profile-') && flow.command !== 'profile-desktop-user-edge-cases') {
      bridge.resetNewDocument(1024, 768, false);
    }

    const t0 = performance.now();
    const report = mcpExecutePracticalFlow(bridge, 'src/engine', flow.command);
    const durationMs = Number((performance.now() - t0).toFixed(2));

    const allPassed = report.judgeVerdict.allGatesPassed;
    console.log(`    Verdict: ${allPassed ? '[PASS]' : '[FAIL]'} in ${durationMs}ms`);
    console.log(`    Active Tiles: ${report.activeTilesAfter} (${report.allocatedKiBAfter} KiB)`);
    console.log(`    Pixel Hash: 0x${report.deterministicHash}`);
    console.log('    Evaluated Behavioral Gates:');

    for (const gate of report.judgeVerdict.gates) {
      totalGates++;
      if (gate.passed) {
        passedGates++;
        console.log(`      ✓ ${gate.gateName}`);
        console.log(`        Measured: ${gate.measured} (Budget: ${gate.budget})`);
      } else {
        failedGates++;
        console.error(`      ✗ ${gate.gateName}`);
        console.error(`        MEASURED: ${gate.measured} | BUDGET: ${gate.budget}`);
      }
    }
    console.log('');
  }

  console.log('================================================================');
  console.log('                       EXECUTIVE SUMMARY                        ');
  console.log('================================================================');
  console.log(`Total Flows Executed : ${flows.length}`);
  console.log(`Total Gates Verified : ${totalGates}`);
  console.log(`Passed Gates         : ${passedGates}`);
  console.log(`Failed Gates         : ${failedGates}`);
  console.log(`Overall Health       : ${failedGates === 0 ? '100% GREEN (PERFECT)' : 'REGRESSION DETECTED'}`);
  console.log('================================================================\n');

  if (failedGates > 0) {
    process.exit(1);
  }
}

main().catch((err) => {
  console.error('[FATAL] MCP Practical Vision runner encountered an uncaught error:', err);
  process.exit(1);
});
