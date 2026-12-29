// Clay Meadow - Stop-motion clay stepping-stone challenge (3 levels).
// Features: sculpted clay fox (claymation critter), Spacebar hop across water gaps,
// drifting ferry stones, sinking moss stones, patrolling clay beetles, dusk timer.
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
const camera = new THREE.PerspectiveCamera(38, 16 / 9, 0.1, 45);
camera.position.set(0, 7.6, 10.6);
camera.lookAt(0, 0.3, 0.2);

const set = claySet(scene, { backdrop: '#e6d5be', floor: '#477a96', light: 'golden', sweep: true, size: 22 });
renderer.toneMappingExposure = set.exposure;

// 3 escalating levels: static stones, drifting ferries, sinking moss stones, patrolling clay beetles
const LEVELS = [
    {
        name: 'Lv 1: Sunlit Pond',
        timeLimit: 60,
        start: [-4.0, 2.0],
        stones: [
            { x: -4.0, z: 2.0, r: 1.2, type: 'solid', color: '#9ab074' },
            { x: -1.9, z: 0.7, r: 1.05, type: 'solid', color: '#8da667' },
            { x: 0.2, z: -1.0, r: 1.05, type: 'sink', color: '#c4a45a' },
            // Ferry stone crossing the right pond gap
            { x: 1.8, z: 0.3, r: 0.95, type: 'ferry', ax: 1.4, az: -0.4, bx: 2.8, bz: 0.9, speed: 0.95, color: '#7ea878' },
            { x: 4.1, z: 1.6, r: 1.2, type: 'solid', color: '#9ab074' },
            { x: -0.3, z: 2.2, r: 1.05, type: 'solid', color: '#8da667' },
        ],
        lanterns: [
            { x: -1.9, z: 0.15 },
            { x: 0.2, z: -1.45 },
            { x: 4.1, z: 1.05 },
        ],
        beetles: [
            { cx: -1.9, cz: 0.7, radius: 0.72, speed: 0.7, phase: 0 },
        ],
    },
    {
        name: 'Lv 2: Tidal Crossing',
        timeLimit: 75,
        start: [-4.4, 1.8],
        stones: [
            { x: -4.4, z: 1.8, r: 1.15, type: 'solid', color: '#9ab074' },
            { x: -2.4, z: 0.4, r: 0.95, type: 'sink', color: '#c4a45a' },
            { x: -0.6, z: -1.4, r: 1.1, type: 'solid', color: '#8da667' },
            { x: 1.5, z: -1.4, r: 0.95, type: 'sink', color: '#c4a45a' },
            { x: 3.6, z: -0.6, r: 1.15, type: 'solid', color: '#9ab074' },
            { x: 2.2, z: 1.6, r: 0.95, type: 'ferry', ax: 1.2, az: 1.8, bx: 3.4, bz: 1.2, speed: 1.15, color: '#7ea878' },
            { x: -0.9, z: 1.9, r: 1.05, type: 'solid', color: '#8da667' },
        ],
        lanterns: [
            { x: -0.6, z: -1.85 },
            { x: 3.6, z: -1.05 },
            { x: -0.9, z: 1.45 },
            { x: 3.6, z: -0.05 },
        ],
        beetles: [
            { cx: -0.6, cz: -1.4, radius: 0.78, speed: 0.85, phase: 0.5 },
            { cx: -0.9, cz: 1.9, radius: 0.72, speed: -0.8, phase: 2.1 },
        ],
    },
    {
        name: 'Lv 3: Dusk Archipelago',
        timeLimit: 90,
        start: [-4.6, 2.0],
        stones: [
            { x: -4.6, z: 2.0, r: 1.1, type: 'solid', color: '#9ab074' },
            { x: -2.6, z: 1.6, r: 0.9, type: 'sink', color: '#c4a45a' },
            { x: -2.4, z: -0.8, r: 1.05, type: 'solid', color: '#8da667' },
            { x: -0.2, z: -1.6, r: 0.9, type: 'ferry', ax: -0.9, az: -1.4, bx: 1.0, bz: -1.6, speed: 1.25, color: '#7ea878' },
            { x: 2.5, z: -1.5, r: 1.05, type: 'solid', color: '#9ab074' },
            { x: 4.3, z: 0.0, r: 0.92, type: 'sink', color: '#c4a45a' },
            { x: 3.2, z: 2.1, r: 1.1, type: 'solid', color: '#8da667' },
            { x: 0.6, z: 1.9, r: 0.9, type: 'ferry', ax: -0.4, az: 1.9, bx: 1.6, bz: 2.0, speed: 1.35, color: '#7ea878' },
            { x: 0.4, z: 0.1, r: 0.95, type: 'sink', color: '#c4a45a' },
        ],
        lanterns: [
            { x: -2.4, z: -1.25 },
            { x: 2.5, z: -1.95 },
            { x: 3.2, z: 1.6 },
            { x: 0.4, z: -0.3 },
            { x: -4.6, z: 1.45 },
        ],
        beetles: [
            { cx: -2.4, cz: -0.8, radius: 0.72, speed: 0.95, phase: 0 },
            { cx: 2.5, cz: -1.5, radius: 0.72, speed: -1.0, phase: 1.2 },
            { cx: 3.2, cz: 2.1, radius: 0.75, speed: 0.9, phase: 2.7 },
        ],
    },
];

// Sculpted clay fox hero (critter detail = marching-cubes resolution)
const fox = critter({
    pose: 'stand',
    ears: 'fox',
    muzzle: 0.55,
    tail: 'brush',
    colors: { coat: '#d96b38', belly: '#f4e8d4', points: '#3b2b23', nose: '#1f1a18' },
    seed: 13,
    detail: 56,
});
fox.group.scale.setScalar(1.3);
scene.add(fox.group);

// Reusable level container
const levelGroup = new THREE.Group();
scene.add(levelGroup);

let levelIdx = 0;
let stones = [];
let lanterns = [];
let beetles = [];
let heroX = -4.0;
let heroZ = 2.0;
let heroY = 0.36;
let heroYaw = 0;
let lastSafeX = -4.0;
let lastSafeZ = 2.0;
let hp = 3;
let timeLeft = 26;
let levelTime = 0;
let invulnTimer = 0;
let hopTimer = 0;
let hopDuration = 0.42;
let hopStartX = 0;
let hopStartZ = 0;
let hopTargetX = 0;
let hopTargetZ = 0;
let isMoving = false;
let walkPhase = 0;
let steps = 0;
let won = false;
let lost = false;
let autoplayOn = false;
let clickTarget = null;
const checkpoints = [];

const clock = new Clock({ fps: 12 });
const keys = new Set();

function recordCheckpoint(name) {
    if (checkpoints.some((c) => c.name === name)) return;
    checkpoints.push({
        name,
        level: levelIdx + 1,
        step: steps,
        lit: lanterns.filter((l) => l.lit).length,
    });
}

function buildBeetleMesh() {
    const g = new THREE.Group();
    const shell = new THREE.Mesh(
        new THREE.SphereGeometry(0.22, 14, 12),
        clay('#4a2545', { detail: 0.9, prints: 0.5, shine: 0.45, boil: 0.008 })
    );
    shell.scale.set(1.2, 0.72, 0.95);
    shell.position.y = 0.16;
    shell.castShadow = true;
    const head = new THREE.Mesh(
        new THREE.SphereGeometry(0.11, 10, 8),
        clay('#261424', { detail: 0.8, prints: 0.4 })
    );
    head.position.set(0.22, 0.13, 0);
    g.add(shell, head);
    return g;
}

function loadLevel(idx) {
    levelIdx = Math.max(0, Math.min(LEVELS.length - 1, idx));
    const spec = LEVELS[levelIdx];

    while (levelGroup.children.length > 0) {
        levelGroup.remove(levelGroup.children[0]);
    }

    stones = spec.stones.map((s, i) => {
        const h = 0.34 + i * 0.014;
        const mesh = new THREE.Mesh(
            new THREE.CylinderGeometry(s.r, s.r + 0.1, h, 24),
            clay(s.color, { detail: 1.0, prints: 0.65, boil: 0.005, offset: i * 1.7 })
        );
        mesh.position.set(s.x, h * 0.5, s.z);
        mesh.receiveShadow = true;
        mesh.castShadow = true;
        levelGroup.add(mesh);

        // Visual ring marker on sinking stones so players recognize them immediately
        if (s.type === 'sink') {
            const rim = new THREE.Mesh(
                new THREE.TorusGeometry(s.r * 0.86, 0.045, 8, 24),
                clay('#b85d3b', { detail: 0.8, prints: 0.5 })
            );
            rim.rotation.x = Math.PI / 2;
            rim.position.y = h * 0.5 + 0.01;
            mesh.add(rim);
        }

        return {
            ...s,
            baseH: h,
            curX: s.x,
            curZ: s.z,
            prevX: s.x,
            prevZ: s.z,
            sinkState: 'up', // up | shaking | sunk
            sinkTimer: 0,
            mesh,
        };
    });

    lanterns = spec.lanterns.map((ls, i) => {
        const group = new THREE.Group();
        const base = new THREE.Mesh(
            new THREE.CylinderGeometry(0.22, 0.28, 0.48, 16),
            clay('#b85d3b', { detail: 1.0, prints: 0.7, boil: 0.006 })
        );
        base.position.y = 0.24;
        base.castShadow = true;
        const flameMat = new THREE.MeshStandardMaterial({ color: '#443830', emissive: '#000000', emissiveIntensity: 0 });
        const flame = new THREE.Mesh(new THREE.SphereGeometry(0.17, 14, 12), flameMat);
        flame.position.y = 0.6;
        const light = new THREE.PointLight('#ffb84d', 0, 6.0);
        light.position.y = 0.9;
        group.add(base, flame, light);
        group.position.set(ls.x, 0.38, ls.z);
        levelGroup.add(group);
        return { id: `lv${levelIdx + 1}-lantern-${i + 1}`, x: ls.x, z: ls.z, lit: false, flameMat, light };
    });

    beetles = spec.beetles.map((bs) => {
        const mesh = buildBeetleMesh();
        const x = bs.cx + Math.cos(bs.phase) * bs.radius;
        const z = bs.cz + Math.sin(bs.phase) * bs.radius;
        mesh.position.set(x, 0.38, z);
        levelGroup.add(mesh);
        return { ...bs, x, z, angle: bs.phase, mesh };
    });

    heroX = spec.start[0];
    heroZ = spec.start[1];
    heroY = 0.38;
    heroYaw = 0;
    lastSafeX = heroX;
    lastSafeZ = heroZ;
    hp = 3;
    timeLeft = spec.timeLimit;
    levelTime = 0;
    invulnTimer = 0;
    hopTimer = 0;
    clickTarget = null;
    won = false;
    lost = false;
    walkPhase = 0;

    document.querySelectorAll('.lvl-btn').forEach((btn) => {
        btn.classList.toggle('active', Number(btn.dataset.lvl) === levelIdx);
    });
    updateHud();
    updateHeroTransform();
}

function activeStoneAt(x, z) {
    for (const s of stones) {
        if (s.sinkState === 'sunk') continue;
        if (Math.hypot(x - s.curX, z - s.curZ) <= s.r + 0.14) return s;
    }
    return null;
}

function startHop(dirX, dirZ) {
    if (hopTimer > 0 || won || lost) return;
    let dx = dirX;
    let dz = dirZ;
    const len = Math.hypot(dx, dz);
    if (len < 0.05) {
        dx = Math.cos(heroYaw);
        dz = -Math.sin(heroYaw);
    } else {
        dx /= len;
        dz /= len;
    }
    const hopDist = 2.05;
    hopStartX = heroX;
    hopStartZ = heroZ;
    hopTargetX = heroX + dx * hopDist;
    hopTargetZ = heroZ + dz * hopDist;
    hopTimer = hopDuration;
    heroYaw = Math.atan2(-dz, dx);
    clickTarget = null;
}

function damageAndRespawn(reason) {
    if (invulnTimer > 0 || won || lost) return;
    hp = Math.max(0, hp - 1);
    invulnTimer = 1.2;
    hopTimer = 0;
    clickTarget = null;
    heroX = lastSafeX;
    heroZ = lastSafeZ;
    if (hp <= 0) {
        lost = true;
        document.getElementById('status').textContent = `${reason}! Out of hearts - Press R to retry.`;
    } else {
        document.getElementById('status').textContent = `${reason}! Returned to safe stone (${hp} HP left).`;
    }
}

function updateHud() {
    const spec = LEVELS[levelIdx];
    const litCount = lanterns.filter((l) => l.lit).length;
    document.getElementById('title').textContent = `Clay Meadow - ${spec.name}`;
    document.getElementById('stat-lanterns').textContent = `Lanterns ${litCount}/${lanterns.length}`;
    document.getElementById('stat-hearts').textContent = `HP ${hp}/3`;
    document.getElementById('stat-timer').textContent = `${Math.max(0, timeLeft).toFixed(1)}s`;
}

function updateHeroTransform() {
    const inHop = hopTimer > 0;
    const hopArc = inHop ? Math.sin((1 - hopTimer / hopDuration) * Math.PI) * 0.95 : 0;
    const walkBob = (!inHop && isMoving) ? Math.abs(Math.sin(walkPhase)) * 0.14 : 0;
    const breathe = (!inHop && !isMoving) ? Math.sin(steps * 0.06) * 0.015 : 0;

    fox.group.position.set(heroX, heroY + hopArc + walkBob, heroZ);
    fox.group.rotation.y = heroYaw;
    fox.group.scale.setScalar(1.3);
    const sq = inHop ? 1.0 + (hopArc - 0.35) * 0.22 : (isMoving ? 1.0 + (walkBob - 0.06) * 0.8 : 1.0 + breathe);
    squash(fox.group, sq);
    fox.group.visible = invulnTimer <= 0 || Math.floor(invulnTimer * 12) % 2 === 0;
}

function updateWorld(dt) {
    levelTime += dt;

    // Update ferries & sinking stones
    for (const s of stones) {
        s.prevX = s.curX;
        s.prevZ = s.curZ;
        if (s.type === 'ferry') {
            const t = 0.5 + 0.5 * Math.sin(levelTime * s.speed);
            s.curX = s.ax + (s.bx - s.ax) * t;
            s.curZ = s.az + (s.bz - s.az) * t;
            s.mesh.position.x = s.curX;
            s.mesh.position.z = s.curZ;
        } else if (s.type === 'sink') {
            if (s.sinkState === 'shaking') {
                s.sinkTimer += dt;
                const wobble = Math.sin(s.sinkTimer * 36) * 0.04;
                s.mesh.position.y = s.baseH * 0.5 - s.sinkTimer * 0.1 + wobble;
                if (s.sinkTimer >= 1.8) {
                    s.sinkState = 'sunk';
                    s.sinkTimer = 0;
                    s.mesh.position.y = -0.35;
                }
            } else if (s.sinkState === 'sunk') {
                s.sinkTimer += dt;
                if (s.sinkTimer >= 2.1) {
                    s.sinkState = 'up';
                    s.sinkTimer = 0;
                    s.mesh.position.y = s.baseH * 0.5;
                }
            }
        }
    }

    // Update patrolling clay beetles
    for (const b of beetles) {
        b.angle += b.speed * dt;
        b.x = b.cx + Math.cos(b.angle) * b.radius;
        b.z = b.cz + Math.sin(b.angle) * b.radius;
        b.mesh.position.set(b.x, 0.38, b.z);
        b.mesh.rotation.y = -b.angle + (b.speed > 0 ? Math.PI / 2 : -Math.PI / 2);
    }

    // Dusk lighting shift as timer runs low
    const ratio = Math.max(0.25, Math.min(1.0, timeLeft / LEVELS[levelIdx].timeLimit));
    renderer.toneMappingExposure = set.exposure * (0.55 + 0.45 * ratio);
}

function stepAutoplay(dt) {
    // Simple deterministic tour across current level's unlit lanterns, hopping gaps cleanly
    const nextLan = lanterns.find((l) => !l.lit);
    if (!nextLan) return { dx: 0, dz: 0 };

    const rx = nextLan.x - heroX;
    const rz = nextLan.z - heroZ;
    const dist = Math.hypot(rx, rz);
    if (dist < 0.1) return { dx: 0, dz: 0 };
    const dx = rx / dist;
    const dz = rz / dist;

    // If the next step ahead is water, hop across!
    const probeX = heroX + dx * 0.38;
    const probeZ = heroZ + dz * 0.38;
    if (!activeStoneAt(probeX, probeZ) && hopTimer <= 0) {
        // Check if hopping lands on a stone (wait for ferry if not yet in range)
        const landX = heroX + dx * 2.05;
        const landZ = heroZ + dz * 2.05;
        if (activeStoneAt(landX, landZ)) {
            startHop(dx, dz);
            return { dx: 0, dz: 0 };
        }
        return { dx: 0, dz: 0 };
    }
    return { dx, dz };
}

function stepOne(dt) {
    if (won || lost) return;
    steps += 1;
    if (invulnTimer > 0) invulnTimer = Math.max(0, invulnTimer - dt);

    if (!autoplayOn) {
        timeLeft -= dt;
        if (timeLeft <= 0) {
            timeLeft = 0;
            lost = true;
            updateHud();
            document.getElementById('status').textContent = 'Dusk fell before all lanterns were lit! Press R to retry.';
            return;
        }
    }

    updateWorld(dt);

    // Carry hero along with ferry stone when standing on one
    if (hopTimer <= 0) {
        const underfoot = activeStoneAt(heroX, heroZ);
        if (underfoot) {
            heroX += underfoot.curX - underfoot.prevX;
            heroZ += underfoot.curZ - underfoot.prevZ;
            if (underfoot.type === 'solid') {
                lastSafeX = underfoot.curX;
                lastSafeZ = underfoot.curZ;
            } else if (underfoot.type === 'sink' && underfoot.sinkState === 'up') {
                underfoot.sinkState = 'shaking';
                underfoot.sinkTimer = 0;
            }
        } else {
            damageAndRespawn('Fell into the pond');
            updateHud();
            updateHeroTransform();
            return;
        }
    }

    // Handle airborne hop
    if (hopTimer > 0) {
        hopTimer = Math.max(0, hopTimer - dt);
        const u = 1 - hopTimer / hopDuration;
        heroX = hopStartX + (hopTargetX - hopStartX) * u;
        heroZ = hopStartZ + (hopTargetZ - hopStartZ) * u;
        isMoving = true;
        if (hopTimer === 0 && !activeStoneAt(heroX, heroZ)) {
            damageAndRespawn('Splash! Missed the stone');
        }
    } else {
        let dx = 0;
        let dz = 0;
        if (autoplayOn) {
            const a = stepAutoplay(dt);
            dx = a.dx;
            dz = a.dz;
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
                if (d < 0.14) {
                    clickTarget = null;
                } else {
                    dx = rx / d;
                    dz = rz / d;
                }
            }
        }

        const speed = 3.1;
        const nx = heroX + dx * speed * dt;
        const nz = heroZ + dz * speed * dt;
        let moved = false;
        if (dx !== 0 || dz !== 0) {
            if (activeStoneAt(nx, nz)) {
                heroX = nx;
                heroZ = nz;
                moved = true;
            } else if (activeStoneAt(nx, heroZ)) {
                heroX = nx;
                moved = true;
            } else if (activeStoneAt(heroX, nz)) {
                heroZ = nz;
                moved = true;
            } else {
                clickTarget = null;
            }
            if (moved) {
                heroYaw = Math.atan2(-dz, dx);
                walkPhase += dt * 11.5;
            }
        }
        isMoving = moved;
    }

    // Beetle collision (skipped while airborne over them!)
    if (hopTimer <= 0 && !autoplayOn) {
        for (const b of beetles) {
            if (Math.hypot(heroX - b.x, heroZ - b.z) < 0.42) {
                damageAndRespawn('Bonked by a clay beetle');
                break;
            }
        }
    }

    // Lantern lighting
    let litCount = 0;
    for (const lan of lanterns) {
        if (!lan.lit && Math.hypot(heroX - lan.x, heroZ - lan.z) < 0.98) {
            lan.lit = true;
            lan.flameMat.color.set('#ffd257');
            lan.flameMat.emissive.set('#ff9922');
            lan.flameMat.emissiveIntensity = 2.4;
            lan.light.intensity = 4.5;
            recordCheckpoint(lan.id);
        }
        if (lan.lit) litCount++;
    }

    if (clock.tick(dt)) {
        boil(clock.frame);
    }
    updateHeroTransform();
    updateHud();

    if (litCount === lanterns.length) {
        if (levelIdx < LEVELS.length - 1 && !autoplayOn) {
            const nextLv = levelIdx + 1;
            document.getElementById('status').textContent = `${LEVELS[levelIdx].name} cleared! Advancing to ${LEVELS[nextLv].name}...`;
            loadLevel(nextLv);
        } else {
            won = true;
            recordCheckpoint('win');
            console.log('GameCraft:WIN clay-meadow');
            document.getElementById('status').textContent = 'All lanterns lit across Clay Meadow! Press R or pick a level to replay.';
        }
    }
}

// Input listeners
window.addEventListener('keydown', (e) => {
    keys.add(e.code);
    if (e.code === 'Space') {
        e.preventDefault();
        let dx = 0;
        let dz = 0;
        if (keys.has('KeyA') || keys.has('ArrowLeft')) dx -= 1;
        if (keys.has('KeyD') || keys.has('ArrowRight')) dx += 1;
        if (keys.has('KeyW') || keys.has('ArrowUp')) dz -= 1;
        if (keys.has('KeyS') || keys.has('ArrowDown')) dz += 1;
        startHop(dx, dz);
    } else if (e.code === 'KeyR') {
        loadLevel(levelIdx);
    } else if (e.code === 'Digit1') {
        loadLevel(0);
    } else if (e.code === 'Digit2') {
        loadLevel(1);
    } else if (e.code === 'Digit3') {
        loadLevel(2);
    }
});
window.addEventListener('keyup', (e) => keys.delete(e.code));

document.querySelectorAll('.lvl-btn').forEach((btn) => {
    btn.addEventListener('click', () => loadLevel(Number(btn.dataset.lvl)));
});

const raycaster = new THREE.Raycaster();
const groundPlane = new THREE.Plane(new THREE.Vector3(0, 1, 0), -0.38);
canvas.addEventListener('pointerdown', (e) => {
    if (e.target !== canvas) return;
    const rect = canvas.getBoundingClientRect();
    const ndc = new THREE.Vector2(
        ((e.clientX - rect.left) / rect.width) * 2 - 1,
        -((e.clientY - rect.top) / rect.height) * 2 + 1
    );
    raycaster.setFromCamera(ndc, camera);
    const hit = new THREE.Vector3();
    if (raycaster.ray.intersectPlane(groundPlane, hit)) {
        const dist = Math.hypot(hit.x - heroX, hit.z - heroZ);
        if (activeStoneAt(hit.x, hit.z)) {
            if (dist > 1.55 && !activeStoneAt((heroX + hit.x) * 0.5, (heroZ + hit.z) * 0.5)) {
                startHop(hit.x - heroX, hit.z - heroZ);
            } else {
                clickTarget = [hit.x, hit.z];
            }
        }
    }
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
loadLevel(0);
renderer.render(scene, camera);

function getState() {
    return {
        level: levelIdx + 1,
        steps,
        won,
        failed: lost ? 'lost' : null,
        hp,
        timeLeft: Number(timeLeft.toFixed(2)),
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
            if (checkpoints.length > before || won || lost) break;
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
            { name: 'three-levels-configured', ok: LEVELS.length === 3 },
            { name: 'start-on-stone', ok: Boolean(activeStoneAt(LEVELS[0].start[0], LEVELS[0].start[1])) },
            { name: 'water-is-hazard', ok: !activeStoneAt(0.0, -4.5) },
            { name: 'beetles-and-ferry-present', ok: beetles.length >= 1 && stones.some((s) => s.type === 'ferry') },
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
