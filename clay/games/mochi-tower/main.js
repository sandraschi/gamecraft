// Mochi Tower - Viscoelastic delayed-compression squishy stacking on the GameCraft clay track.
import * as THREE from 'three';
import { clay, claySet, eye, Clock, boil, squash } from 'claymation';
import { setMuted, playPlop, playHarmonyChord, playSplatTopple } from '/clay/vendor/squishy-sfx.js';

const params = new URLSearchParams(window.location.search);
const VERIFY = params.get('verify') === '1';
if (VERIFY) setMuted(true);

const GOAL_STACK = 6;
const TIP_LIMIT = 0.72;
const PASTRY_COLORS = ['#f7b2c4', '#f2e8d4', '#8cc474', '#e8aa54', '#f28b79', '#c8a2e0'];

const canvas = document.getElementById('c');
const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, preserveDrawingBuffer: true });
renderer.setPixelRatio(VERIFY ? 1 : Math.min(window.devicePixelRatio, 2));
renderer.shadowMap.enabled = true;
renderer.shadowMap.type = THREE.PCFShadowMap;
renderer.toneMapping = THREE.ACESFilmicToneMapping;

const scene = new THREE.Scene();
const camera = new THREE.PerspectiveCamera(36, 16 / 9, 0.1, 40);
camera.position.set(0, 3.8, 9.2);
camera.lookAt(0, 2.2, 0);

const set = claySet(scene, { backdrop: '#f2e4d6', floor: '#cfb89c', light: 'golden', sweep: true, size: 16 });
renderer.toneMappingExposure = set.exposure;

// Bamboo plate base
const plate = new THREE.Mesh(
    new THREE.CylinderGeometry(1.55, 1.35, 0.24, 32),
    clay('#8d6e48', { detail: 0.9, prints: 0.5, boil: 0.004 })
);
plate.position.set(0, 0.12, 0);
plate.receiveShadow = true;
scene.add(plate);

function makeSquishyMesh(colorIdx) {
    const group = new THREE.Group();
    const geom = new THREE.SphereGeometry(0.68, 26, 20);
    geom.scale(1.18, 0.68, 1.05);
    const mat = clay(PASTRY_COLORS[colorIdx % PASTRY_COLORS.length], {
        detail: 0.85,
        prints: 0.45,
        boil: 0.008,
        shine: 0.35,
        offset: colorIdx * 2.5,
    });
    const body = new THREE.Mesh(geom, mat);
    body.castShadow = true;
    body.receiveShadow = true;
    group.add(body);

    const eL = eye(0.09);
    const eR = eye(0.09);
    eL.position.set(-0.2, 0.05, 0.66);
    eR.position.set(0.2, 0.05, 0.66);
    group.add(eL, eR);
    scene.add(group);
    return group;
}

const clock = new Clock({ fps: 12 });
let stack = []; // { mesh, x, y, compression, targetComp, load }
let active = null; // { mesh, x, y, vy, phase: 'swing'|'fall', swingT }
let steps = 0;
let won = false;
let failed = null;
let autoplayOn = false;
let leanX = 0;
const checkpoints = [];

function recordCheckpoint(name) {
    if (checkpoints.some((c) => c.name === name)) return;
    checkpoints.push({ name, step: steps, height: stack.length, lean: +leanX.toFixed(3) });
}

function stackTopY() {
    let y = 0.24;
    for (const item of stack) {
        y += 0.78 * (1.0 - item.compression * 0.32);
    }
    return y;
}

function spawnNextSquishy() {
    const idx = stack.length;
    const mesh = makeSquishyMesh(idx);
    const y = Math.max(3.6, stackTopY() + 1.8);
    active = { mesh, x: 0, y, vy: 0, phase: 'swing', swingT: idx * 0.7 };
    mesh.position.set(0, y, 0);
}

function dropActive() {
    if (won || failed || !active || active.phase !== 'swing') return;
    active.phase = 'fall';
    active.vy = 0;
}

// Pure stability helper (also used by selfTest)
function computeTowerLean(offsets) {
    let weighted = 0;
    let totalW = 0;
    for (let i = 0; i < offsets.length; i++) {
        const w = 1 + i * 0.35;
        weighted += offsets[i] * w;
        totalW += w;
    }
    return totalW > 0 ? weighted / totalW : 0;
}

function stepOne(dt) {
    if (won || failed) return;
    steps += 1;

    // Delayed viscoelastic compression of stacked squishies
    let curY = 0.24;
    for (let i = 0; i < stack.length; i++) {
        const item = stack[i];
        const above = stack.length - 1 - i;
        item.targetComp = Math.min(0.65, 0.14 + above * 0.1);
        item.compression += (item.targetComp - item.compression) * Math.min(1, dt * 1.4);
        const h = 0.78 * (1.0 - item.compression * 0.32);
        item.y = curY + h * 0.5;
        curY += h;
        // Lean amplifies gently with height as lower squishies sag
        const sagShift = leanX * (i * 0.14) * item.compression;
        item.mesh.position.set(item.x + sagShift, item.y, 0);
        item.mesh.rotation.z = -leanX * 0.22 * (i + 1) * 0.25;
        item.mesh.scale.setScalar(1.0);
        squash(item.mesh, 1.0 - item.compression * 0.38);
    }

    if (active) {
        if (active.phase === 'swing') {
            active.swingT += dt * (2.2 + stack.length * 0.22);
            active.x = Math.sin(active.swingT) * 1.85;
            active.y = Math.max(3.6, curY + 1.8);
            active.mesh.position.set(active.x, active.y, 0);
            if (autoplayOn && Math.abs(active.x + leanX * 0.3) < 0.08) {
                dropActive();
            }
        } else if (active.phase === 'fall') {
            active.vy -= 14.0 * dt;
            active.y += active.vy * dt;
            const landY = curY + 0.39;
            if (active.y <= landY) {
                // Landed on stack!
                const landedX = active.x;
                const refX = stack.length ? stack[stack.length - 1].x : 0;
                const offset = Math.abs(landedX - refX);
                stack.push({
                    mesh: active.mesh,
                    x: landedX,
                    y: landY,
                    compression: 0.45, // initial impact squash before viscoelastic rebound/settle
                    targetComp: 0.14,
                });
                active = null;
                leanX = computeTowerLean(stack.map((s) => s.x));
                if (offset > 0.85 || Math.abs(leanX) > TIP_LIMIT) {
                    playSplatTopple();
                    failed = 'tower-tipped';
                } else {
                    playPlop(stack.length);
                    if (stack.length === 2) recordCheckpoint('stack-2');
                    if (stack.length === 4) recordCheckpoint('stack-4');
                    if (stack.length >= GOAL_STACK) {
                        playHarmonyChord(true);
                        won = true;
                        recordCheckpoint('win');
                        console.log('GameCraft:WIN mochi-tower');
                    } else {
                        spawnNextSquishy();
                    }
                }
            } else {
                active.mesh.position.set(active.x, active.y, 0);
            }
        }
    }

    // Smooth camera pan upward as tower grows
    const targetCamY = Math.max(3.8, curY + 1.4);
    camera.position.y += (targetCamY - camera.position.y) * Math.min(1, dt * 3);
    camera.lookAt(0, Math.max(1.8, curY * 0.6), 0);

    if (clock.tick(dt)) {
        boil(clock.frame);
    }

    const statusEl = document.getElementById('status');
    if (won) {
        statusEl.textContent = `TOWER COMPLETE! ${GOAL_STACK} soft squishies stacked cleanly!`;
    } else if (failed) {
        statusEl.textContent = 'The mochi tower tipped over! Reload to try again.';
    } else {
        statusEl.textContent = `SPACE / Click to drop! Stacked: ${stack.length}/${GOAL_STACK} | Lean: ${leanX.toFixed(2)}`;
    }
}

window.addEventListener('keydown', (e) => {
    if (e.code === 'Space') { e.preventDefault(); dropActive(); }
});
canvas.addEventListener('click', dropActive);

function resize() {
    const w = VERIFY ? 960 : (window.innerWidth || 960);
    const h = VERIFY ? 540 : (window.innerHeight || 540);
    renderer.setSize(w, h, false);
    camera.aspect = w / h;
    camera.updateProjectionMatrix();
}
window.addEventListener('resize', resize);
resize();
spawnNextSquishy();
renderer.render(scene, camera);

function getState() {
    return {
        steps,
        height: stack.length,
        lean: +leanX.toFixed(3),
        won,
        failed,
        autoplay: autoplayOn,
        checkpoints: checkpoints.map((c) => ({ ...c })),
    };
}

window.__gamecraft = {
    ready: true,
    state: getState,
    autoplay() {
        autoplayOn = true;
        recordCheckpoint('start');
    },
    step(n = 1) {
        const before = checkpoints.length;
        for (let i = 0; i < n; i++) {
            stepOne(1 / 60);
            if (checkpoints.length > before || won || failed) break;
        }
        return getState();
    },
    render() {
        boil(clock.frame);
        renderer.render(scene, camera);
    },
    selfTest() {
        const offCenter = Math.abs(computeTowerLean([0.9, 1.0, 1.1])) > TIP_LIMIT;
        const centered = Math.abs(computeTowerLean([0.05, -0.04, 0.02, -0.03])) < TIP_LIMIT;
        const checks = [
            { name: 'off-center-tips-tower', ok: offCenter },
            { name: 'centered-stack-stable', ok: centered },
            { name: 'goal-is-six', ok: GOAL_STACK === 6 },
        ];
        return {
            pass: checks.every((c) => c.ok),
            checks,
            summary: `${checks.filter((c) => c.ok).length}/${checks.length} mochi-tower checks passed`,
        };
    },
};

if (!VERIFY) {
    let lastTs = performance.now();
    function loop(now) {
        requestAnimationFrame(loop);
        const dt = Math.min(0.05, (now - lastTs) / 1000);
        lastTs = now;
        stepOne(dt);
        renderer.render(scene, camera);
    }
    requestAnimationFrame(loop);
}
