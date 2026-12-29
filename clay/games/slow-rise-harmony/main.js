// Slow-Rise Harmony - Viscoelastic Japanese squishy timing puzzle on the GameCraft clay track.
import * as THREE from 'three';
import { clay, claySet, eye, Clock, boil, squash } from 'claymation';
import { setMuted, playSquish, playRisePop, playHarmonyChord, playMissBoing } from '/clay/vendor/squishy-sfx.js';

const params = new URLSearchParams(window.location.search);
const VERIFY = params.get('verify') === '1';
if (VERIFY) setMuted(true);

const SQUISHY_SPECS = [
    { key: '1', name: 'Mochi Cat',      riseSec: 0.6, color: '#f7b2c4', x: -2.7, shape: 'mochi' },
    { key: '2', name: 'Matcha Melonpan', riseSec: 1.2, color: '#8cc474', x: -0.9, shape: 'bun' },
    { key: '3', name: 'Golden Taiyaki',  riseSec: 1.8, color: '#e6a84c', x: 0.9,  shape: 'loaf' },
    { key: '4', name: 'Jumbo Peach',     riseSec: 2.4, color: '#f28b79', x: 2.7,  shape: 'peach' },
];

// 3 rounds: 2 squishies -> 3 squishies -> all 4 squishies
const ROUNDS = [
    { name: 'round-1', active: [0, 1], windowSec: 0.35 },
    { name: 'round-2', active: [0, 1, 2], windowSec: 0.35 },
    { name: 'round-3', active: [0, 1, 2, 3], windowSec: 0.38 },
];

const canvas = document.getElementById('c');
const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, preserveDrawingBuffer: true });
renderer.setPixelRatio(VERIFY ? 1 : Math.min(window.devicePixelRatio, 2));
renderer.shadowMap.enabled = true;
renderer.shadowMap.type = THREE.PCFShadowMap;
renderer.toneMapping = THREE.ACESFilmicToneMapping;

const scene = new THREE.Scene();
const camera = new THREE.PerspectiveCamera(34, 16 / 9, 0.1, 40);
camera.position.set(0, 4.4, 8.8);
camera.lookAt(0, 0.7, 0);

const set = claySet(scene, { backdrop: '#f5e6dc', floor: '#d6bfa8', light: 'studio', sweep: true, size: 16 });
renderer.toneMappingExposure = set.exposure;

// Wooden pastry tray
const tray = new THREE.Mesh(
    new THREE.BoxGeometry(7.8, 0.24, 2.6),
    clay('#9c6e46', { detail: 0.9, prints: 0.5, boil: 0.004 })
);
tray.position.set(0, 0.12, 0);
tray.receiveShadow = true;
scene.add(tray);

const raycaster = new THREE.Raycaster();
const squishies = SQUISHY_SPECS.map((spec, idx) => {
    const group = new THREE.Group();
    const geom = new THREE.SphereGeometry(0.68, 28, 22);
    if (spec.shape === 'bun') geom.scale(1.08, 0.82, 1.08);
    else if (spec.shape === 'loaf') geom.scale(1.18, 0.76, 0.9);
    else if (spec.shape === 'peach') geom.scale(1.05, 1.02, 1.0);
    else geom.scale(1.0, 0.86, 1.0);

    const mat = clay(spec.color, { detail: 0.8, prints: 0.45, boil: 0.008, shine: 0.35, offset: idx * 3 });
    const body = new THREE.Mesh(geom, mat);
    body.position.y = 0.56;
    body.castShadow = true;
    body.receiveShadow = true;
    body.userData.squishyIdx = idx;
    group.add(body);

    // Cute kawaii eyes on front
    const eL = eye(0.11);
    const eR = eye(0.11);
    eL.position.set(-0.22, 0.62, 0.58);
    eR.position.set(0.22, 0.62, 0.58);
    group.add(eL, eR);

    // Glow halo ring that flashes gold on full rebound
    const ringMat = new THREE.MeshBasicMaterial({ color: '#f6c96e', transparent: true, opacity: 0.0 });
    const ring = new THREE.Mesh(new THREE.TorusGeometry(0.76, 0.05, 8, 28), ringMat);
    ring.rotation.x = Math.PI / 2;
    ring.position.y = 0.04;
    group.add(ring);

    group.position.set(spec.x, 0.24, 0);
    scene.add(group);

    return {
        ...spec,
        idx,
        group,
        body,
        ringMat,
        compression: 0, // 0 = puffed, 1 = squished flat
        pressedInRound: false,
        finishedAt: null, // simTime when compression returned to 0
    };
});

const clock = new Clock({ fps: 12 });
let roundIdx = 0;
let simTime = 0;
let steps = 0;
let won = false;
let autoplayOn = false;
let roundStartSim = 0;
const checkpoints = [];

function recordCheckpoint(name) {
    if (checkpoints.some((c) => c.name === name)) return;
    checkpoints.push({ name, step: steps, round: roundIdx + 1 });
}

function resetRoundVisuals() {
    const activeSet = new Set(ROUNDS[roundIdx].active);
    squishies.forEach((sq, i) => {
        sq.compression = 0;
        sq.pressedInRound = false;
        sq.finishedAt = null;
        sq.ringMat.opacity = 0;
        sq.group.visible = activeSet.has(i);
    });
    roundStartSim = simTime;
    updateButtons();
}

function pressSquishy(idx) {
    if (won) return;
    const round = ROUNDS[roundIdx];
    if (!round.active.includes(idx)) return;
    const sq = squishies[idx];
    sq.compression = 1.0;
    sq.pressedInRound = true;
    sq.finishedAt = null;
    sq.ringMat.opacity = 0.15;
    playSquish(idx);
}

function checkHarmony(activeList, finishTimes, windowSec) {
    if (finishTimes.length !== activeList.length) return { ok: false, spread: Infinity };
    const minT = Math.min(...finishTimes);
    const maxT = Math.max(...finishTimes);
    const spread = maxT - minT;
    return { ok: spread <= windowSec, spread };
}

function stepOne(dt) {
    if (won) return;
    steps += 1;
    simTime += dt;
    const round = ROUNDS[roundIdx];

    // Scripted autoplay: stagger presses by (maxRise - riseSec) so all finish on the exact same beat!
    if (autoplayOn) {
        const maxRise = Math.max(...round.active.map((i) => squishies[i].riseSec));
        const elapsed = simTime - roundStartSim;
        for (const i of round.active) {
            const sq = squishies[i];
            const triggerAt = 0.25 + (maxRise - sq.riseSec);
            if (!sq.pressedInRound && elapsed >= triggerAt) {
                pressSquishy(i);
            }
        }
    }

    // Viscoelastic slow-rise update
    for (const i of round.active) {
        const sq = squishies[i];
        if (sq.compression > 0) {
            sq.compression = Math.max(0, sq.compression - dt / sq.riseSec);
            if (sq.compression === 0 && sq.pressedInRound && sq.finishedAt === null) {
                sq.finishedAt = simTime;
                sq.ringMat.opacity = 0.9;
                playRisePop(i);
            }
        } else if (sq.ringMat.opacity > 0) {
            sq.ringMat.opacity = Math.max(0, sq.ringMat.opacity - dt * 0.6);
        }
    }

    // Check if all active squishies have completed their rise
    const allFinished = round.active.every((i) => squishies[i].finishedAt !== null);
    if (allFinished) {
        const times = round.active.map((i) => squishies[i].finishedAt);
        const res = checkHarmony(round.active, times, round.windowSec);
        if (res.ok) {
            recordCheckpoint(round.name);
            if (roundIdx + 1 < ROUNDS.length) {
                playHarmonyChord(false);
                roundIdx += 1;
                resetRoundVisuals();
            } else {
                playHarmonyChord(true);
                won = true;
                recordCheckpoint('win');
                console.log('GameCraft:WIN slow-rise-harmony');
            }
        } else {
            // Missed the harmony window - reset this round
            playMissBoing();
            resetRoundVisuals();
        }
    }

    if (clock.tick(dt)) {
        boil(clock.frame);
    }
    syncVisuals();
}

function syncVisuals() {
    for (const sq of squishies) {
        sq.group.scale.setScalar(1.0);
        // Deep slow-rise squash: compression=1 -> scaleY=0.45, widens smoothly
        const sy = 1.0 - sq.compression * 0.55;
        squash(sq.group, sy);
    }
    const round = ROUNDS[Math.min(roundIdx, ROUNDS.length - 1)];
    const statusEl = document.getElementById('status');
    if (won) {
        statusEl.textContent = 'HARMONY MASTER! All 3 slow-rise squishy chords completed!';
    } else {
        const names = round.active.map((i) => `[${i + 1}] ${squishies[i].name} (${squishies[i].riseSec}s)`).join(', ');
        statusEl.textContent = `Round ${roundIdx + 1}/3 - Press slowest first so all finish rising together: ${names}`;
    }
}

function updateButtons() {
    const bar = document.getElementById('btnBar');
    bar.innerHTML = '';
    const activeSet = new Set(ROUNDS[Math.min(roundIdx, ROUNDS.length - 1)].active);
    squishies.forEach((sq, i) => {
        const btn = document.createElement('button');
        btn.className = 'sq-btn';
        btn.disabled = !activeSet.has(i) || won;
        btn.textContent = `[${sq.key}] ${sq.name} (${sq.riseSec}s)`;
        btn.addEventListener('click', () => pressSquishy(i));
        bar.appendChild(btn);
    });
}

canvas.addEventListener('click', (e) => {
    const rect = canvas.getBoundingClientRect();
    const ndc = new THREE.Vector2(
        ((e.clientX - rect.left) / rect.width) * 2 - 1,
        -((e.clientY - rect.top) / rect.height) * 2 + 1
    );
    raycaster.setFromCamera(ndc, camera);
    const hits = raycaster.intersectObjects(squishies.map((s) => s.body), false);
    if (hits.length) pressSquishy(hits[0].object.userData.squishyIdx);
});

window.addEventListener('keydown', (e) => {
    if (e.key >= '1' && e.key <= '4') pressSquishy(parseInt(e.key, 10) - 1);
});

function resize() {
    const w = VERIFY ? 960 : (window.innerWidth || 960);
    const h = VERIFY ? 540 : (window.innerHeight || 540);
    renderer.setSize(w, h, false);
    camera.aspect = w / h;
    camera.updateProjectionMatrix();
}
window.addEventListener('resize', resize);
resize();
resetRoundVisuals();
syncVisuals();
renderer.render(scene, camera);

function getState() {
    return {
        steps,
        round: roundIdx + 1,
        won,
        failed: null,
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
            if (checkpoints.length > before || won) break;
        }
        return getState();
    },
    render() {
        boil(clock.frame);
        syncVisuals();
        renderer.render(scene, camera);
    },
    selfTest() {
        // Negative check: simultaneous press of 0.6s and 1.2s squishies must FAIL the 0.35s window
        const simultaneous = checkHarmony([0, 1], [0.6, 1.2], 0.35);
        // Positive check: staggered press (0.6s delay on fast squishy) must PASS
        const staggered = checkHarmony([0, 1], [1.2, 1.2], 0.35);
        const checks = [
            { name: 'simultaneous-misses-harmony', ok: !simultaneous.ok },
            { name: 'staggered-hits-harmony', ok: staggered.ok },
            { name: 'four-squishies-built', ok: squishies.length === 4 },
        ];
        return {
            pass: checks.every((c) => c.ok),
            checks,
            summary: `${checks.filter((c) => c.ok).length}/${checks.length} slow-rise checks passed`,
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
