// Clay Meadow - First verified GameCraft claymation game.
// Implements the full window.__gamecraft contract (ready, state, autoplay, step, render, selfTest).
import * as THREE from 'three';
import { clay, claySet, critter, Clock, boil, squash } from 'claymation';

const params = new URLSearchParams(window.location.search);
const VERIFY = params.get('verify') === '1';

const canvas = document.getElementById('c');
const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, preserveDrawingBuffer: true });
renderer.setPixelRatio(VERIFY ? 1 : Math.min(window.devicePixelRatio, 2));
renderer.shadowMap.enabled = true;
renderer.shadowMap.type = THREE.PCFShadowMap;
renderer.toneMapping = THREE.ACESFilmicToneMapping;

const scene = new THREE.Scene();
const camera = new THREE.PerspectiveCamera(36, 16 / 9, 0.1, 40);
camera.position.set(0, 6.2, 8.8);
camera.lookAt(0, 0.4, 0);

const set = claySet(scene, { backdrop: '#e6d5be', floor: '#4f829c', light: 'golden', sweep: true, size: 18 });
renderer.toneMappingExposure = set.exposure;

// Stepping stone islands (safe ground where the clay fox can walk)
const STONES = [
    { x: -3.2, z: 1.6, r: 1.35, color: '#9ab074' },
    { x: -1.4, z: 0.4, r: 1.25, color: '#8da667' },
    { x: 0.4,  z: -0.9, r: 1.3, color: '#9ab074' },
    { x: 2.2,  z: -0.1, r: 1.25, color: '#8da667' },
    { x: 3.3,  z: 1.4, r: 1.35, color: '#9ab074' },
    { x: 0.4,  z: 1.6, r: 1.25, color: '#8da667' },
];

STONES.forEach((st, idx) => {
    const h = 0.34 + idx * 0.015;
    const mesh = new THREE.Mesh(
        new THREE.CylinderGeometry(st.r, st.r + 0.12, h, 24),
        clay(st.color, { detail: 1.0, prints: 0.65, boil: 0.005, offset: st.x })
    );
    mesh.position.set(st.x, h * 0.5, st.z);
    mesh.receiveShadow = true;
    mesh.castShadow = true;
    scene.add(mesh);
});

// Three terracotta lanterns placed near the back edge of their stones
const LANTERN_SPECS = [
    { id: 'lantern-1', x: -1.4, z: -0.15 },
    { id: 'lantern-2', x: 0.4,  z: -1.45 },
    { id: 'lantern-3', x: 3.3,  z: 0.85 },
];

const lanterns = LANTERN_SPECS.map((spec) => {
    const group = new THREE.Group();
    const base = new THREE.Mesh(
        new THREE.CylinderGeometry(0.24, 0.3, 0.52, 16),
        clay('#b85d3b', { detail: 1.0, prints: 0.7, boil: 0.006 })
    );
    base.position.y = 0.26;
    base.castShadow = true;
    const flameMat = new THREE.MeshStandardMaterial({ color: '#443830', emissive: '#000000', emissiveIntensity: 0 });
    const flame = new THREE.Mesh(new THREE.SphereGeometry(0.18, 14, 12), flameMat);
    flame.position.y = 0.64;
    const light = new THREE.PointLight('#ffb84d', 0, 5.5);
    light.position.y = 0.9;
    group.add(base, flame, light);
    group.position.set(spec.x, 0.36, spec.z);
    scene.add(group);
    return { ...spec, lit: false, flameMat, light };
});

// Sculpted clay fox hero (critter detail is marching-cubes grid resolution, default 90)
const fox = critter({
    pose: 'stand',
    ears: 'fox',
    muzzle: 0.55,
    tail: 'brush',
    colors: { coat: '#d96b38', belly: '#f4e8d4', points: '#3b2b23', nose: '#1f1a18' },
    seed: 13,
    detail: 56,
});
fox.group.scale.setScalar(1.45);
scene.add(fox.group);

const clock = new Clock({ fps: 12 });
const keys = new Set();
let clickTarget = null;
let isMoving = false;
let walkPhase = 0;

window.addEventListener('keydown', (e) => {
    keys.add(e.code);
    if (e.code === 'KeyR') resetGame();
});
window.addEventListener('keyup', (e) => keys.delete(e.code));

// Click / tap any stone to walk there
const raycaster = new THREE.Raycaster();
const groundPlane = new THREE.Plane(new THREE.Vector3(0, 1, 0), -0.38);
canvas.addEventListener('pointerdown', (e) => {
    const rect = canvas.getBoundingClientRect();
    const ndc = new THREE.Vector2(
        ((e.clientX - rect.left) / rect.width) * 2 - 1,
        -((e.clientY - rect.top) / rect.height) * 2 + 1
    );
    raycaster.setFromCamera(ndc, camera);
    const hit = new THREE.Vector3();
    if (raycaster.ray.intersectPlane(groundPlane, hit) && onStone(hit.x, hit.z)) {
        clickTarget = [hit.x, hit.z];
    }
});

let heroX = -3.2;
let heroZ = 1.6;
let heroYaw = 0;
let steps = 0;
let won = false;
let autoplayOn = false;
let wpIdx = 0;
const checkpoints = [];

function resetGame() {
    heroX = -3.2;
    heroZ = 1.6;
    heroYaw = 0;
    won = false;
    clickTarget = null;
    walkPhase = 0;
    for (const lan of lanterns) {
        lan.lit = false;
        lan.flameMat.color.set('#443830');
        lan.flameMat.emissive.set('#000000');
        lan.flameMat.emissiveIntensity = 0;
        lan.light.intensity = 0;
    }
    updateHeroTransform();
}

const TOUR_WAYPOINTS = [
    [-1.4, 0.4],
    [0.4, -0.9],
    [2.2, -0.1],
    [3.3, 1.4],
];

function onStone(x, z) {
    return STONES.some((s) => Math.hypot(x - s.x, z - s.z) <= s.r + 0.12);
}

function recordCheckpoint(name) {
    if (checkpoints.some((c) => c.name === name)) return;
    checkpoints.push({ name, step: steps, lit: lanterns.filter((l) => l.lit).length });
}

function updateHeroTransform() {
    fox.group.position.set(heroX, 0.38, heroZ);
    fox.group.rotation.y = heroYaw;
    const hop = isMoving ? Math.abs(Math.sin(walkPhase)) : 0;
    const breathe = isMoving ? 0 : Math.sin(steps * 0.06) * 0.015;
    fox.group.position.y = 0.38 + hop * 0.16;
    fox.group.scale.setScalar(1.45);
    squash(fox.group, 1.0 + (isMoving ? (hop - 0.4) * 0.14 : breathe));
}

function stepOne(dt) {
    if (won) return;
    steps += 1;

    let dx = 0, dz = 0;
    if (autoplayOn && wpIdx < TOUR_WAYPOINTS.length) {
        const [tx, tz] = TOUR_WAYPOINTS[wpIdx];
        const rx = tx - heroX;
        const rz = tz - heroZ;
        const d = Math.hypot(rx, rz);
        if (d < 0.18) {
            wpIdx += 1;
        } else {
            dx = rx / d;
            dz = rz / d;
        }
    } else {
        if (keys.has('KeyA') || keys.has('ArrowLeft')) dx -= 1;
        if (keys.has('KeyD') || keys.has('ArrowRight')) dx += 1;
        if (keys.has('KeyW') || keys.has('ArrowUp')) dz -= 1;
        if (keys.has('KeyS') || keys.has('ArrowDown')) dz += 1;
        if (dx !== 0 || dz !== 0) {
            clickTarget = null;
            const len = Math.hypot(dx, dz);
            dx /= len;
            dz /= len;
        } else if (clickTarget) {
            const [tx, tz] = clickTarget;
            const rx = tx - heroX;
            const rz = tz - heroZ;
            const d = Math.hypot(rx, rz);
            if (d < 0.12) {
                clickTarget = null;
            } else {
                dx = rx / d;
                dz = rz / d;
            }
        }
    }

    const speed = 2.8;
    const nx = heroX + dx * speed * dt;
    const nz = heroZ + dz * speed * dt;
    let moved = false;
    if (dx !== 0 || dz !== 0) {
        if (onStone(nx, nz)) {
            heroX = nx;
            heroZ = nz;
            moved = true;
        } else if (onStone(nx, heroZ)) {
            heroX = nx;
            moved = true;
        } else if (onStone(heroX, nz)) {
            heroZ = nz;
            moved = true;
        } else {
            clickTarget = null;
        }
        if (moved) {
            heroYaw = Math.atan2(-dz, dx);
            walkPhase += dt * 11.0;
        }
    }
    isMoving = moved;

    // Check lantern lighting
    let litCount = 0;
    for (const lan of lanterns) {
        if (!lan.lit && Math.hypot(heroX - lan.x, heroZ - lan.z) < 0.95) {
            lan.lit = true;
            lan.flameMat.color.set('#ffd257');
            lan.flameMat.emissive.set('#ff9922');
            lan.flameMat.emissiveIntensity = 2.2;
            lan.light.intensity = 4.0;
            recordCheckpoint(lan.id);
        }
        if (lan.lit) litCount++;
    }

    if (clock.tick(dt)) {
        boil(clock.frame);
    }
    updateHeroTransform();

    document.getElementById('status').textContent = won
        ? 'All 3 terracotta lanterns lit! Press R to play again.'
        : `WASD / Arrows or click a stone to walk. Lanterns lit: ${litCount}/3`;

    if (litCount === lanterns.length && !won) {
        won = true;
        recordCheckpoint('win');
        console.log('GameCraft:WIN clay-meadow');
        document.getElementById('status').textContent = 'All 3 terracotta lanterns lit! You win! (Press R to replay)';
    }
}

function resize() {
    const w = VERIFY ? 960 : (window.innerWidth || 960);
    const h = VERIFY ? 540 : (window.innerHeight || 540);
    renderer.setSize(w, h, false);
    camera.aspect = w / h;
    camera.updateProjectionMatrix();
}
window.addEventListener('resize', resize);
resize();
updateHeroTransform();
renderer.render(scene, camera);

function getState() {
    return {
        steps,
        won,
        failed: null,
        autoplay: autoplayOn,
        lit: lanterns.filter((l) => l.lit).length,
        checkpoints: checkpoints.map((c) => ({ ...c })),
    };
}

// GameCraft verification contract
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
        updateHeroTransform();
        renderer.render(scene, camera);
    },
    selfTest() {
        const checks = [
            { name: 'start-on-stone', ok: onStone(-3.2, 1.6) },
            { name: 'water-blocks-movement', ok: !onStone(0.0, -3.5) },
            { name: 'three-lanterns-present', ok: lanterns.length === 3 },
        ];
        return {
            pass: checks.every((c) => c.ok),
            checks,
            summary: `${checks.filter((c) => c.ok).length}/${checks.length} clay-meadow checks passed`,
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
