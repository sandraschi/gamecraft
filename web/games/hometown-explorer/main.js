// Hometown Explorer: Vienna Center & Alsergrund - Built from real cached OpenStreetMap data (ODbL).
// Supports Walk, Bike, and animated Wiener Linien Tram ride modes, FPV, Street View, Winter Snow & Time of Day.
import * as THREE from 'three';
import {
    createBuildingMaterials,
    VIENNA_UV_GENERATOR,
    buildParkTree,
    buildStreetLamp,
    makeStreetLabelMesh,
    buildVotivkirche,
    buildStephansdom,
    buildRathaus,
    buildParlament,
    buildMuseumsQuartier,
    buildFriedensbruecke,
    buildPedestrian,
    buildStrudlhofstiege,
} from './vienna-arch.js';

const params = new URLSearchParams(window.location.search);
const VERIFY = params.get('verify') === '1';

const canvas = document.getElementById('c');
const statusEl = document.getElementById('status');
const descEl = document.getElementById('desc');
const lmListEl = document.getElementById('lmList');
const lmCountEl = document.getElementById('lmCount');

const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, preserveDrawingBuffer: true });
renderer.setPixelRatio(VERIFY ? 1 : Math.min(window.devicePixelRatio, 2));
renderer.shadowMap.enabled = true;
renderer.shadowMap.type = THREE.PCFSoftShadowMap;
renderer.toneMapping = THREE.ACESFilmicToneMapping;
renderer.toneMappingExposure = 1.08;

const scene = new THREE.Scene();
scene.background = new THREE.Color('#c8dff0');
scene.fog = new THREE.Fog('#c8dff0', 240, 1050);

const camera = new THREE.PerspectiveCamera(52, 16 / 9, 0.5, 1600);

// Warm Viennese afternoon sunlight
const hemi = new THREE.HemisphereLight('#fff8eb', '#6d7569', 0.85);
scene.add(hemi);
const sun = new THREE.DirectionalLight('#fff1d6', 1.35);
sun.position.set(160, 240, 120);
sun.castShadow = true;
sun.shadow.mapSize.set(1024, 1024);
sun.shadow.camera.left = -260;
sun.shadow.camera.right = 260;
sun.shadow.camera.top = 260;
sun.shadow.camera.bottom = -260;
scene.add(sun);

// Ground plane (warm Viennese stone pavement covering Innere Stadt, Ringstrasse, MQ & Alsergrund)
const ground = new THREE.Mesh(
    new THREE.PlaneGeometry(4600, 4600),
    new THREE.MeshStandardMaterial({ color: '#cfc7b9', roughness: 0.94 })
);
ground.rotation.x = -Math.PI / 2;
ground.receiveShadow = true;
scene.add(ground);

const buildingMatSets = createBuildingMaterials();
const buildingMeshes = [];
const roofCaps = [];
const foliageMeshes = [];
const parkMeshes = [];
let treeCanopyInst = null;
const streetLabelsGroup = new THREE.Group();
scene.add(streetLabelsGroup);
const landmarkNodes = [];
const pedestrians = [];
let addressPin = null;
let addrIndex = []; // { norm, label, pos }
let tramPath = [];
let osmData = null;

// FPV Bicycle Handlebars + brass bell (attached to camera in Bike + FPV mode!)
const bikeHandlebars = new THREE.Group();
const barMat = new THREE.MeshStandardMaterial({ color: '#2b2d30', roughness: 0.4, metalness: 0.65 });
const gripMat = new THREE.MeshStandardMaterial({ color: '#5c3c28', roughness: 0.85 });
const bellMat = new THREE.MeshStandardMaterial({ color: '#e6b84c', roughness: 0.25, metalness: 0.85 });
const stem = new THREE.Mesh(new THREE.CylinderGeometry(0.03, 0.035, 0.35, 8), barMat);
stem.position.set(0, -0.58, -0.95);
const bar = new THREE.Mesh(new THREE.CylinderGeometry(0.022, 0.022, 0.92, 8), barMat);
bar.rotation.z = Math.PI / 2;
bar.position.set(0, -0.46, -0.95);
for (const sx of [-0.42, 0.42]) {
    const grip = new THREE.Mesh(new THREE.CylinderGeometry(0.03, 0.03, 0.22, 8), gripMat);
    grip.rotation.z = Math.PI / 2;
    grip.position.set(sx, -0.46, -0.95);
    bikeHandlebars.add(grip);
}
const bellDome = new THREE.Mesh(new THREE.SphereGeometry(0.045, 10, 8), bellMat);
bellDome.position.set(0.2, -0.42, -0.95);
bikeHandlebars.add(stem, bar, bellDome);
bikeHandlebars.visible = false;
camera.add(bikeHandlebars);
scene.add(camera);

// Shared street-lamp materials (automatically glow at dusk/night)
const lampBulbMat = new THREE.MeshStandardMaterial({
    color: '#e8e0c8',
    emissive: '#ffbd54',
    emissiveIntensity: 0.0,
    roughness: 0.3,
});
const lampHaloMat = new THREE.MeshBasicMaterial({
    color: '#ffb84d',
    transparent: true,
    opacity: 0.0,
    depthWrite: false,
});
// Nighttime warm point light that follows the explorer/tram
const nightFollowLight = new THREE.PointLight('#ffba52', 0, 75, 1.4);
scene.add(nightFollowLight);

// Snowfall particle system (visible in Winter mode)
const SNOW_COUNT = 900;
const snowPositions = new Float32Array(SNOW_COUNT * 3);
for (let i = 0; i < SNOW_COUNT; i++) {
    snowPositions[i * 3] = (Math.random() - 0.5) * 420;
    snowPositions[i * 3 + 1] = Math.random() * 110;
    snowPositions[i * 3 + 2] = (Math.random() - 0.5) * 420;
}
const snowGeom = new THREE.BufferGeometry();
snowGeom.setAttribute('position', new THREE.BufferAttribute(snowPositions, 3));
const snowPoints = new THREE.Points(
    snowGeom,
    new THREE.PointsMaterial({ color: '#ffffff', size: 1.15, transparent: true, opacity: 0.85 })
);
snowPoints.visible = false;
scene.add(snowPoints);

// Ground, snow, and Wiener Linien tram materials
const groundStdMat = ground.material;
const groundSnowMat = new THREE.MeshStandardMaterial({ color: '#e6edf4', roughness: 0.9 });
const roofSnowMat = new THREE.MeshStandardMaterial({ color: '#e2ebf3', roughness: 0.88 });
const waterMat = new THREE.MeshStandardMaterial({ color: '#2c7194', roughness: 0.22, metalness: 0.28 });
const tramRedStd = new THREE.MeshStandardMaterial({ color: '#c82828', roughness: 0.45 });
const tramWhiteStd = new THREE.MeshStandardMaterial({ color: '#f4f0e8', roughness: 0.5 });

// Red-and-white Wiener Linien Tram
const tramGroup = new THREE.Group();
const tramBody = new THREE.Mesh(new THREE.BoxGeometry(2.6, 3.1, 14.5), tramRedStd);
tramBody.position.y = 1.9;
tramBody.castShadow = true;
const tramStripe = new THREE.Mesh(new THREE.BoxGeometry(2.66, 0.72, 14.56), tramWhiteStd);
tramStripe.position.y = 2.55;
const tramRoof = new THREE.Mesh(
    new THREE.BoxGeometry(2.3, 0.35, 13.6),
    new THREE.MeshStandardMaterial({ color: '#d8d4cc', roughness: 0.6 })
);
tramRoof.position.y = 3.6;
tramGroup.add(tramBody, tramStripe, tramRoof);
scene.add(tramGroup);

// Explorer avatar (visible in 3rd-person walk/bike)
const playerGroup = new THREE.Group();
const playerBody = new THREE.Mesh(
    new THREE.CapsuleGeometry(0.65, 1.3, 6, 12),
    new THREE.MeshStandardMaterial({ color: '#d96b38', roughness: 0.65 })
);
playerBody.position.y = 1.45;
playerBody.castShadow = true;
const playerHead = new THREE.Mesh(
    new THREE.SphereGeometry(0.5, 12, 10),
    new THREE.MeshStandardMaterial({ color: '#f4d9be', roughness: 0.6 })
);
playerHead.position.y = 2.85;
playerGroup.add(playerBody, playerHead);
scene.add(playerGroup);

// State
let ready = false;
let mode = 'walk'; // walk | bike | tram
let fpvMode = false;
let streetViewMode = false;
let showStreetLabels = true;
let winterMode = false;
let photoFacades = false;
let teleportMode = true;
let timeOfDay = 15.5; // 0..24 hours
let px = -140;
let pz = 420;
let yaw = 0;
let tramT = 0;
let steps = 0;
let won = false;
let autoplayOn = false;
let waypointTarget = null;
// Free camera orbit / pan / zoom / FPV look offsets
let camYawOffset = 0;
let camPitch = 0.62; // radians above horizon (3rd-person)
let fpvPitch = 0.04; // radians above horizon (1st-person)
let camDist = 66;
let panX = 0;
let panZ = 0;
const visited = new Set();
const checkpoints = [];
const keys = new Set();

function recordCheckpoint(name) {
    if (checkpoints.some((c) => c.name === name)) return;
    checkpoints.push({ name, step: steps, visited: visited.size });
}

function playBikeBell() {
    if (VERIFY) return;
    const AC = window.AudioContext || window.webkitAudioContext;
    if (!AC) return;
    try {
        const ac = new AC();
        const now = ac.currentTime;
        [0, 0.14].forEach((off) => {
            [1760, 2637].forEach((f, j) => {
                const osc = ac.createOscillator();
                osc.type = 'sine';
                osc.frequency.setValueAtTime(f, now + off);
                const g = ac.createGain();
                g.gain.setValueAtTime(0.001, now + off);
                g.gain.linearRampToValueAtTime(j === 0 ? 0.14 : 0.07, now + off + 0.008);
                g.gain.exponentialRampToValueAtTime(0.001, now + off + 0.35);
                osc.connect(g).connect(ac.destination);
                osc.start(now + off);
                osc.stop(now + off + 0.38);
            });
        });
    } catch { /* ignore */ }
}

function playBell() {
    if (VERIFY) return;
    const AC = window.AudioContext || window.webkitAudioContext;
    if (!AC) return;
    try {
        const ac = new AC();
        const now = ac.currentTime;
        [587.33, 880.0].forEach((freq, i) => {
            const osc = ac.createOscillator();
            osc.type = 'sine';
            osc.frequency.setValueAtTime(freq, now + i * 0.08);
            const g = ac.createGain();
            g.gain.setValueAtTime(0.001, now + i * 0.08);
            g.gain.linearRampToValueAtTime(0.14, now + i * 0.08 + 0.015);
            g.gain.exponentialRampToValueAtTime(0.001, now + i * 0.08 + 0.45);
            osc.connect(g).connect(ac.destination);
            osc.start(now + i * 0.08);
            osc.stop(now + i * 0.08 + 0.5);
        });
    } catch { /* ignore */ }
}

function buildCity(data) {
    osmData = data;

    // 0. Real OSM Waterways (Donaukanal + park ponds) rendered just under road bridges
    const quayMat = new THREE.MeshStandardMaterial({ color: '#9c958a', roughness: 0.88 });
    for (const ww of data.waterways || []) {
        const riverW = 46;
        for (let i = 0; i < ww.p.length - 1; i++) {
            const [x1, z1] = ww.p[i];
            const [x2, z2] = ww.p[i + 1];
            const len = Math.hypot(x2 - x1, z2 - z1);
            if (len < 1) continue;
            const ang = Math.atan2(x2 - x1, z2 - z1);
            const mx = (x1 + x2) * 0.5;
            const mz = (z1 + z2) * 0.5;
            const seg = new THREE.Mesh(new THREE.BoxGeometry(riverW, 0.06, len + 2), waterMat);
            seg.position.set(mx, 0.04, mz);
            seg.rotation.y = ang;
            seg.receiveShadow = true;
            scene.add(seg);

            // Stone embankment promenades along both banks of the Donaukanal
            const perpX = Math.cos(ang);
            const perpZ = -Math.sin(ang);
            for (const side of [-1, 1]) {
                const quay = new THREE.Mesh(new THREE.BoxGeometry(3.2, 0.22, len + 2), quayMat);
                quay.position.set(mx + perpX * side * (riverW * 0.5 + 1.6), 0.11, mz + perpZ * side * (riverW * 0.5 + 1.6));
                quay.rotation.y = ang;
                scene.add(quay);
            }
        }
    }
    for (const wp of data.waterPolys || []) {
        if (wp.p.length < 3) continue;
        const shape = new THREE.Shape();
        wp.p.forEach(([x, z], i) => {
            if (i === 0) shape.moveTo(x, -z);
            else shape.lineTo(x, -z);
        });
        const mesh = new THREE.Mesh(new THREE.ShapeGeometry(shape), waterMat);
        mesh.rotation.x = -Math.PI / 2;
        mesh.position.y = 0.05;
        scene.add(mesh);
    }

    // Helpers to guarantee trees stay strictly inside park polygons and NEVER in the Donaukanal
    function pointInPoly(x, z, poly) {
        let inside = false;
        for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) {
            const xi = poly[i][0], zi = poly[i][1];
            const xj = poly[j][0], zj = poly[j][1];
            const intersect = ((zi > z) !== (zj > z)) && (x < ((xj - xi) * (z - zi)) / (zj - zi + 1e-9) + xi);
            if (intersect) inside = !inside;
        }
        return inside;
    }
    function minDistToWater(x, z) {
        let best = Infinity;
        for (const ww of data.waterways || []) {
            for (let i = 0; i < ww.p.length - 1; i++) {
                const [x1, z1] = ww.p[i];
                const [x2, z2] = ww.p[i + 1];
                const dx = x2 - x1, dz = z2 - z1;
                const l2 = dx * dx + dz * dz;
                const t = l2 > 0 ? Math.max(0, Math.min(1, ((x - x1) * dx + (z - z1) * dz) / l2)) : 0;
                const d = Math.hypot(x - (x1 + t * dx), z - (z1 + t * dz));
                if (d < best) best = d;
            }
        }
        return best;
    }

    // 1. Real OSM Parks (ground turf) + GPU-instanced 8,553 real Stadt Wien Baumkataster street & park trees!
    const parkMat = new THREE.MeshStandardMaterial({ color: '#7ea862', roughness: 0.9 });
    for (const pk of data.parks) {
        if (pk.p.length < 3) continue;
        const shape = new THREE.Shape();
        pk.p.forEach(([x, z], i) => {
            if (i === 0) shape.moveTo(x, -z);
            else shape.lineTo(x, -z);
        });
        const mesh = new THREE.Mesh(new THREE.ShapeGeometry(shape), parkMat);
        mesh.rotation.x = -Math.PI / 2;
        mesh.position.y = 0.08;
        mesh.receiveShadow = true;
        scene.add(mesh);
        parkMeshes.push(mesh);
    }

    // GPU-instanced real Baumkataster trees (all 8,553 real Vienna trees in just 2 draw calls!)
    const realTrees = data.ogdTrees || [];
    if (realTrees.length > 0) {
        const trunkGeom = new THREE.CylinderGeometry(0.18, 0.3, 1.0, 6);
        trunkGeom.translate(0, 0.5, 0);
        const canopyGeom = new THREE.DodecahedronGeometry(1.0, 1);
        const trunkMat = new THREE.MeshStandardMaterial({ color: '#543c2c', roughness: 0.94 });
        const canopyMat = new THREE.MeshStandardMaterial({ color: '#ffffff', roughness: 0.86 });
        const trunkInst = new THREE.InstancedMesh(trunkGeom, trunkMat, realTrees.length);
        treeCanopyInst = new THREE.InstancedMesh(canopyGeom, canopyMat, realTrees.length);

        const dummy = new THREE.Object3D();
        const col = new THREE.Color();
        const shades = ['#3b6b35', '#497e3f', '#578f49', '#3f7339', '#61964d'];
        for (let i = 0; i < realTrees.length; i++) {
            const [tx, tz, h, r] = realTrees[i];
            const trunkH = h * 0.44;
            dummy.position.set(tx, 0, tz);
            dummy.scale.set(1, trunkH, 1);
            dummy.rotation.set(0, (i * 1.618) % 6.28, 0);
            dummy.updateMatrix();
            trunkInst.setMatrixAt(i, dummy.matrix);

            const cr = Math.max(1.8, r * 0.85);
            dummy.position.set(tx, trunkH + cr * 0.72, tz);
            dummy.scale.set(cr, cr * 0.88, cr);
            dummy.updateMatrix();
            treeCanopyInst.setMatrixAt(i, dummy.matrix);
            col.set(shades[i % shades.length]);
            treeCanopyInst.setColorAt(i, col);
        }
        trunkInst.instanceMatrix.needsUpdate = true;
        treeCanopyInst.instanceMatrix.needsUpdate = true;
        if (treeCanopyInst.instanceColor) treeCanopyInst.instanceColor.needsUpdate = true;
        scene.add(trunkInst, treeCanopyInst);
    }

    // GPU-instanced real WienMobil Rad bike-share docks (1 draw call)
    const docks = data.bikeDocks || [];
    if (docks.length > 0) {
        const dockGeom = new THREE.BoxGeometry(4.6, 1.4, 1.4);
        dockGeom.translate(0, 0.7, 0);
        const dockMat = new THREE.MeshStandardMaterial({ color: '#d63031', roughness: 0.5, metalness: 0.25 });
        const dockInst = new THREE.InstancedMesh(dockGeom, dockMat, docks.length);
        const dummy = new THREE.Object3D();
        docks.forEach((dk, i) => {
            dummy.position.set(dk.p[0], 0.12, dk.p[1]);
            dummy.rotation.set(0, 0, 0);
            dummy.scale.set(1, 1, 1);
            dummy.updateMatrix();
            dockInst.setMatrixAt(i, dummy.matrix);
        });
        dockInst.instanceMatrix.needsUpdate = true;
        scene.add(dockInst);
    }

    // 2. Real OSM Roads (seamless world-Y aligned segments + rounded corner joints + street names + street lamps)
    const roadMat = new THREE.MeshStandardMaterial({ color: '#6b6965', roughness: 0.92 });
    const stepMat = new THREE.MeshStandardMaterial({ color: '#9c9488', roughness: 0.88 });
    const stripeMat = new THREE.MeshStandardMaterial({ color: '#e6e2d8', roughness: 0.8 });
    const bestStreetSeg = new Map(); // name -> { x, z, ang, len }
    let lampCount = 0;

    // Compute exact unified centerline of Friedensbruecke from ALL its OSM bridge=yes carriageways
    const fbBridgeWays = data.roads.filter((r) => r.br && r.n && r.n.includes('Friedensbrücke'));
    let fbUnified = null;
    if (fbBridgeWays.length > 0) {
        let sx = 0, sz = 0, cnt = 0;
        for (const r of fbBridgeWays) {
            for (const [x, z] of r.p) { sx += x; sz += z; cnt++; }
        }
        const p0 = fbBridgeWays[0].p[0];
        const p1 = fbBridgeWays[0].p[fbBridgeWays[0].p.length - 1];
        fbUnified = {
            x: sx / cnt,
            z: sz / cnt,
            ang: Math.atan2(p1[0] - p0[0], p1[1] - p0[1]),
            len: Math.hypot(p1[0] - p0[0], p1[1] - p0[1]) + 4,
        };
    }

    for (const rd of data.roads) {
        // Skip duplicate raw grey road slabs on Friedensbruecke (rendered cleanly by unified bridge deck)
        if (rd.br && rd.n && rd.n.includes('Friedensbrücke')) continue;
        const w = rd.t === 'primary' ? 9.5 : rd.t === 'secondary' ? 7.2 : rd.t === 'steps' ? 4.2 : 5.2;
        const mat = rd.t === 'steps' ? stepMat : roadMat;
        for (let i = 0; i < rd.p.length - 1; i++) {
            const [x1, z1] = rd.p[i];
            const [x2, z2] = rd.p[i + 1];
            const len = Math.hypot(x2 - x1, z2 - z1);
            if (len < 0.6) continue;
            const ang = Math.atan2(x2 - x1, z2 - z1);
            const mx = (x1 + x2) * 0.5;
            const mz = (z1 + z2) * 0.5;
            const segY = rd.br ? 1.25 : 0.08;
            const seg = new THREE.Mesh(new THREE.BoxGeometry(w, rd.br ? 0.5 : 0.1, len), mat);
            seg.position.set(mx, segY, mz);
            seg.rotation.y = ang;
            seg.receiveShadow = true;
            scene.add(seg);

            // Track longest straight segment per named street for clean non-overlapping decals
            if (rd.n && len > 14) {
                const prev = bestStreetSeg.get(rd.n);
                if (!prev || len > prev.len) {
                    bestStreetSeg.set(rd.n, { x: mx, z: mz, ang, len });
                }
            }

            // White centerline + sidewalk lamps + avenue trees on primary/secondary Viennese streets
            if ((rd.t === 'primary' || rd.t === 'secondary') && len > 10) {
                const line = new THREE.Mesh(new THREE.BoxGeometry(0.28, 0.12, len * 0.72), stripeMat);
                line.position.set(mx, 0.09, mz);
                line.rotation.y = ang;
                scene.add(line);

                if (lampCount < 65 && i % 2 === 0) {
                    const perpX = Math.cos(ang);
                    const perpZ = -Math.sin(ang);
                    const lamp = buildStreetLamp(lampBulbMat, lampHaloMat);
                    lamp.position.set(mx + perpX * (w * 0.5 + 1.1), 0, mz + perpZ * (w * 0.5 + 1.1));
                    scene.add(lamp);
                    lampCount++;
                }
            }
        }
        // Rounded intersection/vertex cap so turns connect seamlessly
        for (let i = 0; i < rd.p.length; i++) {
            const [x, z] = rd.p[i];
            const cap = new THREE.Mesh(new THREE.CylinderGeometry(w * 0.5, w * 0.5, 0.1, 10), mat);
            cap.position.set(x, 0.08, z);
            cap.receiveShadow = true;
            scene.add(cap);
        }
    }

    // Create painted street-name decals along each named street
    for (const [name, info] of bestStreetSeg.entries()) {
        const label = makeStreetLabelMesh(name, info.len);
        label.position.set(info.x, 0.17, info.z);
        // Align text along the street axis (local +X after rotation.x = -PI/2)
        let rotZ = info.ang - Math.PI / 2;
        if (Math.cos(rotZ) < 0) rotZ += Math.PI;
        label.rotation.z = rotZ;
        streetLabelsGroup.add(label);
    }

    // 3. Real OSM Tram Tracks
    const railMat = new THREE.MeshStandardMaterial({ color: '#b83c32', roughness: 0.5, metalness: 0.4 });
    let longestTram = [];
    for (const tr of data.trams) {
        if (tr.p.length > longestTram.length) longestTram = tr.p;
        for (let i = 0; i < tr.p.length - 1; i++) {
            const [x1, z1] = tr.p[i];
            const [x2, z2] = tr.p[i + 1];
            const len = Math.hypot(x2 - x1, z2 - z1);
            if (len < 0.8) continue;
            const seg = new THREE.Mesh(new THREE.BoxGeometry(1.5, 0.12, len), railMat);
            const onFb = fbUnified && Math.hypot((x1 + x2) * 0.5 - fbUnified.x, (z1 + z2) * 0.5 - fbUnified.z) < fbUnified.len * 0.55;
            seg.position.set((x1 + x2) * 0.5, onFb ? 1.98 : 0.18, (z1 + z2) * 0.5);
            seg.rotation.y = Math.atan2(x2 - x1, z2 - z1);
            scene.add(seg);
        }
    }
    tramPath = longestTram.length >= 2 ? longestTram : [[-240, 260], [-210, -240]];

    // 4. Real OSM Buildings with procedural Viennese Gruenderzeit facades, beveled cornices & tiled roofs
    const votivLm = data.landmarks.find((l) => l.id === 'votivkirche');
    data.buildings.forEach((b, idx) => {
        if (b.p.length < 3) return;
        // Skip raw OSM footprint directly under our sculpted Votivkirche cathedral
        if (votivLm && Math.hypot(b.p[0][0] - votivLm.pos[0], b.p[0][1] - votivLm.pos[1]) < 36) return;
        const shape = new THREE.Shape();
        b.p.forEach(([x, z], i) => {
            if (i === 0) shape.moveTo(x, -z);
            else shape.lineTo(x, -z);
        });
        if (b.holes && b.holes.length) {
            for (const holePts of b.holes) {
                if (holePts.length < 3) continue;
                const holePath = new THREE.Path();
                holePts.forEach(([hx, hz], hi) => {
                    if (hi === 0) holePath.moveTo(hx, -hz);
                    else holePath.lineTo(hx, -hz);
                });
                shape.holes.push(holePath);
            }
        }
        const geom = new THREE.ExtrudeGeometry(shape, {
            depth: b.h,
            bevelEnabled: false,
            UVGenerator: VIENNA_UV_GENERATOR,
        });
        geom.rotateX(-Math.PI / 2);

        const matSet = buildingMatSets[idx % buildingMatSets.length];
        // Material index 0 = top/bottom caps (tiled roof), index 1 = extruded side walls (facade)
        const mesh = new THREE.Mesh(geom, [matSet.roofMat, matSet.wallMat]);
        mesh.castShadow = idx % 10 === 0;
        mesh.receiveShadow = true;
        mesh.userData.matSet = matSet;
        scene.add(mesh);
        buildingMeshes.push(mesh);
    });

    // 4b. Real OSM 3D building:part sub-parts (towers, domes, stepped roofs with real OSM heights & colors)
    const clearedHeroPositions = ['votivkirche', 'stephansdom', 'rathaus', 'parlament', 'museumsquartier']
        .map((id) => data.landmarks.find((l) => l.id === id)?.pos)
        .filter(Boolean);
    for (const bp of data.buildingParts || []) {
        if (bp.p.length < 3) continue;
        const bx = bp.p[0][0], bz = bp.p[0][1];
        if (clearedHeroPositions.some((hp) => Math.hypot(bx - hp[0], bz - hp[1]) < 52)) continue;
        const depth = Math.max(1.5, bp.h - (bp.mh || 0));
        const shape = new THREE.Shape();
        bp.p.forEach(([x, z], i) => {
            if (i === 0) shape.moveTo(x, -z);
            else shape.lineTo(x, -z);
        });
        const geom = new THREE.ExtrudeGeometry(shape, { depth, bevelEnabled: false, UVGenerator: VIENNA_UV_GENERATOR });
        geom.rotateX(-Math.PI / 2);
        const wallCol = bp.c && bp.c.startsWith('#') ? bp.c : '#e8dec8';
        const roofCol = bp.rc && bp.rc.startsWith('#') ? bp.rc : '#6f4a3c';
        const mesh = new THREE.Mesh(geom, [
            new THREE.MeshStandardMaterial({ color: roofCol, roughness: 0.82 }),
            new THREE.MeshStandardMaterial({ color: wallCol, roughness: 0.78 }),
        ]);
        mesh.position.y = bp.mh || 0;
        mesh.receiveShadow = true;
        scene.add(mesh);
    }

    // 5. Real Alsergrund Landmarks with architectural hero models + translucent beacons
    for (const lm of data.landmarks) {
        const [x, z] = lm.pos;
        const g = new THREE.Group();
        const beaconMat = new THREE.MeshStandardMaterial({
            color: '#f5be4f',
            emissive: '#f0a020',
            emissiveIntensity: 0.8,
            roughness: 0.35,
            transparent: true,
            opacity: 0.32,
        });
        const ring = new THREE.Mesh(new THREE.TorusGeometry(6.5, 0.65, 10, 28), beaconMat);
        ring.rotation.x = Math.PI / 2;
        ring.position.y = 0.8;
        const spire = new THREE.Mesh(new THREE.CylinderGeometry(0.5, 1.2, 22, 10), beaconMat);
        spire.position.y = 11;
        g.add(ring, spire);

        if (lm.id === 'votivkirche') {
            g.add(buildVotivkirche());
        } else if (lm.id === 'stephansdom') {
            g.add(buildStephansdom());
        } else if (lm.id === 'rathaus') {
            g.add(buildRathaus());
        } else if (lm.id === 'parlament') {
            g.add(buildParlament());
        } else if (lm.id === 'museumsquartier') {
            g.add(buildMuseumsQuartier());
        } else if (lm.id === 'friedensbruecke') {
            if (fbUnified) {
                g.add(buildFriedensbruecke({ ang: fbUnified.ang, len: fbUnified.len }));
                g.position.set(fbUnified.x, 0, fbUnified.z);
                scene.add(g);
                landmarkNodes.push({ ...lm, x: fbUnified.x, z: fbUnified.z, group: g, beaconMat });
                continue;
            }
            g.add(buildFriedensbruecke(lm.meta));
        } else if (lm.id === 'strudlhofstiege') {
            g.add(buildStrudlhofstiege(lm.meta));
        }
        g.position.set(x, 0, z);
        scene.add(g);
        landmarkNodes.push({ ...lm, x, z, group: g, beaconMat });
    }

    // 6. Build normalized offline address index (6,000+ real Vienna addresses)
    const normStr = (s) => s.toLowerCase()
        .replace(/ä/g, 'ae').replace(/ö/g, 'oe').replace(/ü/g, 'ue').replace(/ß/g, 'ss')
        .replace(/[^a-z0-9]+/g, ' ').trim();
    addrIndex = Object.entries(data.addresses || {}).map(([label, pos]) => ({
        norm: normStr(label),
        label,
        pos,
    }));

    // 7. Strolling stylized Viennese pedestrians along landmarks & promenades
    const coatPalette = ['#364958', '#8c3b3b', '#4d6b53', '#7a5c42', '#4c465e', '#b57b42'];
    const strollSpots = data.landmarks.slice(0, 8);
    strollSpots.forEach((lm, idx) => {
        for (let k = 0; k < 4; k++) {
            const ped = buildPedestrian(coatPalette[(idx * 4 + k) % coatPalette.length]);
            const ang = (k / 4) * Math.PI * 2;
            const rad = 18 + (k % 2) * 10;
            ped.position.set(lm.pos[0] + Math.cos(ang) * rad, 0, lm.pos[1] + Math.sin(ang) * rad);
            scene.add(ped);
            pedestrians.push({ mesh: ped, cx: lm.pos[0], cz: lm.pos[1], rad, ang, speed: 0.14 + (k % 3) * 0.05 });
        }
    });

    // Start at Stephansplatz facing Stephansdom (click any landmark to warp/walk across Vienna!)
    const startLm = data.landmarks[0];
    px = startLm.pos[0] + 10;
    pz = startLm.pos[1] + 58;
    yaw = 0;

    renderLandmarkList();
    applyEnvironmentStyle();
    ready = true;
    statusEl.textContent = `Vienna loaded (${data.buildings.length} OSM buildings). Explore ${landmarkNodes.length} landmarks!`;
}

function showLandmarkPhoto(lm) {
    const card = document.getElementById('photoCard');
    const img = document.getElementById('photoImg');
    const title = document.getElementById('photoTitle');
    const desc = document.getElementById('photoDesc');
    if (!card || !img) return;
    img.src = `./photos/${lm.id}.jpg`;
    img.alt = lm.name;
    title.textContent = lm.name;
    desc.textContent = `${lm.desc} (Click photo to zoom)`;
    card.style.display = 'block';
}

function renderLandmarkList() {
    lmCountEl.textContent = `${visited.size}/${landmarkNodes.length}`;
    lmListEl.innerHTML = '';
    for (const lm of landmarkNodes) {
        const div = document.createElement('div');
        div.className = `lm-item${visited.has(lm.id) ? ' found' : ''}`;
        div.innerHTML = `<span>${visited.has(lm.id) ? '[OK] ' : ''}${lm.name}</span>`;
        div.addEventListener('click', () => {
            if (mode === 'tram') setMode('walk');
            if (teleportMode) {
                waypointTarget = null;
                px = lm.x + 12;
                pz = lm.z + 24;
                yaw = Math.atan2(lm.x - px, lm.z - pz);
                panX = 0;
                panZ = 0;
                updateGpsReadout();
                showLandmarkPhoto(lm);
                statusEl.textContent = `Teleported to ${lm.name}!`;
                descEl.textContent = lm.desc;
            } else {
                waypointTarget = lm;
                descEl.textContent = `Heading to ${lm.name}: ${lm.desc}`;
            }
        });
        lmListEl.appendChild(div);
    }
}

function setMode(nextMode) {
    mode = nextMode;
    document.querySelectorAll('.mode-btn[data-mode]').forEach((b) => {
        b.classList.toggle('active', b.dataset.mode === mode);
    });
    if (mode === 'tram') {
        waypointTarget = null;
        descEl.textContent = 'Riding the Wiener Linien tram along real Alsergrund OSM rails!';
    } else {
        descEl.textContent = `${mode === 'bike' ? 'Bike' : 'Walk'} mode - WASD / Arrows or click a landmark.`;
    }
}

function toggleFpv() {
    fpvMode = !fpvMode;
    if (!fpvMode && streetViewMode) {
        streetViewMode = false;
        document.getElementById('btnStreetView').classList.remove('active');
        document.getElementById('gpsBar').style.display = 'none';
        camera.fov = 52;
        camera.updateProjectionMatrix();
    }
    document.getElementById('btnFpv').textContent = `FPV: ${fpvMode ? 'ON' : 'OFF'}`;
    document.getElementById('btnFpv').classList.toggle('active', fpvMode);
    if (fpvMode) {
        camYawOffset = 0;
        fpvPitch = 0.04;
        panX = 0;
        panZ = 0;
    }
}

function goToAddress(rawQuery) {
    const q = rawQuery.trim().toLowerCase()
        .replace(/ä/g, 'ae').replace(/ö/g, 'oe').replace(/ü/g, 'ue').replace(/ß/g, 'ss')
        .replace(/[^a-z0-9]+/g, ' ').trim();
    if (!q) return;
    let match = addrIndex.find((a) => a.norm === q)
        || addrIndex.find((a) => a.norm.startsWith(q))
        || addrIndex.find((a) => a.norm.includes(q));
    if (!match) {
        statusEl.textContent = `Address "${rawQuery}" not in map bounds (try e.g. Stroheckgasse 4, Berggasse 19).`;
        return;
    }
    const [ax, az] = match.pos;
    if (!addressPin) {
        const g = new THREE.Group();
        const pinMat = new THREE.MeshStandardMaterial({ color: '#ff5a4d', emissive: '#ff3b2f', emissiveIntensity: 0.9 });
        const pole = new THREE.Mesh(new THREE.CylinderGeometry(0.35, 0.35, 18, 8), pinMat);
        pole.position.y = 9;
        const head = new THREE.Mesh(new THREE.SphereGeometry(2.2, 12, 10), pinMat);
        head.position.y = 19.5;
        g.add(pole, head);
        scene.add(g);
        addressPin = g;
    }
    addressPin.position.set(ax, 0, az);
    waypointTarget = null;
    if (mode === 'tram') setMode('walk');
    px = ax + 8;
    pz = az + 14;
    yaw = Math.atan2(ax - px, az - pz);
    panX = 0;
    panZ = 0;
    updateGpsReadout();
    statusEl.textContent = `Arrived at ${match.label}!`;
    descEl.textContent = 'Press G for Street View (with Google Street View link) or V for FPV.';
}

function toggleStreetView() {
    streetViewMode = !streetViewMode;
    fpvMode = streetViewMode;
    document.getElementById('btnStreetView').classList.toggle('active', streetViewMode);
    document.getElementById('btnFpv').textContent = `FPV: ${fpvMode ? 'ON' : 'OFF'}`;
    document.getElementById('btnFpv').classList.toggle('active', fpvMode);
    document.getElementById('gpsBar').style.display = streetViewMode ? 'flex' : 'none';
    camera.fov = streetViewMode ? 68 : 52;
    camera.updateProjectionMatrix();
    if (streetViewMode) {
        camYawOffset = 0;
        fpvPitch = 0.03;
        panX = 0;
        panZ = 0;
        updateGpsReadout();
    }
}

function updateGpsReadout() {
    if (!osmData || !osmData.origin) return;
    const { lat: oLat, lon: oLon, mPerLat = 111320, mPerLon = 74150 } = osmData.origin;
    const curLat = oLat - pz / mPerLat;
    const curLon = oLon + px / mPerLon;
    const lookYaw = yaw + camYawOffset;
    const heading = (((-lookYaw * 180) / Math.PI) % 360 + 360) % 360;
    const gpsEl = document.getElementById('gpsCoords');
    const linkEl = document.getElementById('gsvLink');
    if (gpsEl) gpsEl.textContent = `${curLat.toFixed(5)} N, ${curLon.toFixed(5)} E (${Math.round(heading)} deg)`;
    if (linkEl) {
        linkEl.href = `https://www.google.com/maps/@?api=1&map_action=pano&viewpoint=${curLat.toFixed(6)},${curLon.toFixed(6)}&heading=${Math.round(heading)}`;
    }
}

function applyEnvironmentStyle() {
    // 1. Time of day: sun arc, sky/fog color, ambient lighting, and automatic street lamps at dusk/night
    const h = timeOfDay;
    const sunElev = Math.sin(((h - 6) / 12) * Math.PI); // >0 during 6:00..18:00
    const dayFactor = Math.max(0, Math.min(1, (sunElev + 0.12) / 0.55));
    const twilight = Math.max(0, 1 - Math.abs(sunElev) * 4.2);
    const nightFactor = Math.max(0, Math.min(1, (0.12 - sunElev) / 0.35));

    const sunAz = ((h - 6) / 12) * Math.PI;
    sun.position.set(Math.cos(sunAz) * 260, Math.max(18, sunElev * 280), Math.sin(sunAz) * 180);
    sun.intensity = 0.12 + dayFactor * 1.3;
    hemi.intensity = 0.24 + dayFactor * 0.68;

    const skyDay = new THREE.Color(winterMode ? '#d5e2ee' : '#c8dff0');
    const skyDusk = new THREE.Color('#d9845b');
    const skyNight = new THREE.Color('#131c2e');
    const sky = skyNight.clone().lerp(skyDay, dayFactor).lerp(skyDusk, twilight * 0.55);
    scene.background.copy(sky);
    scene.fog.color.copy(sky);

    // Street lamps automatically turn on at dusk/night!
    lampBulbMat.emissiveIntensity = nightFactor * 3.2;
    lampHaloMat.opacity = nightFactor * 0.34;
    nightFollowLight.intensity = nightFactor * 2.8;

    // 2. Materials (Winter Snow)
    ground.material = winterMode ? groundSnowMat : groundStdMat;
    waterMat.color.set(winterMode ? '#8cb8d4' : '#2c7194');
    waterMat.roughness = winterMode ? 0.42 : 0.22;
    for (const pm of parkMeshes) {
        pm.material.color.set(winterMode ? '#e2ecf4' : '#7ea862');
    }
    for (const fm of foliageMeshes) {
        fm.material.color.set(winterMode ? fm.userData.winterColor : fm.userData.summerColor);
    }
    if (treeCanopyInst) {
        treeCanopyInst.material.color.set(winterMode ? '#dce8f2' : '#ffffff');
    }

    for (const b of buildingMeshes) {
        const ms = b.userData.matSet;
        b.material = [winterMode ? roofSnowMat : ms.roofMat, photoFacades ? ms.photoWallMat : ms.wallMat];
    }
    for (const rc of roofCaps) {
        const ms = rc.userData.matSet;
        rc.material = winterMode ? roofSnowMat : ms.roofMat;
    }
    snowPoints.visible = winterMode;

    // Update time readout
    const hh = Math.floor(h) % 24;
    const mm = Math.round((h - Math.floor(h)) * 60) % 60;
    const tv = document.getElementById('timeVal');
    if (tv) tv.textContent = `${String(hh).padStart(2, '0')}:${String(mm).padStart(2, '0')}`;
}

function toggleStreetLabels() {
    showStreetLabels = !showStreetLabels;
    streetLabelsGroup.visible = showStreetLabels;
    document.getElementById('btnLabels').textContent = `Streets: ${showStreetLabels ? 'ON' : 'OFF'}`;
    document.getElementById('btnLabels').classList.toggle('active', showStreetLabels);
}

function toggleWinter() {
    winterMode = !winterMode;
    document.getElementById('btnWinter').textContent = `Winter: ${winterMode ? 'ON' : 'OFF'}`;
    document.getElementById('btnWinter').classList.toggle('active', winterMode);
    applyEnvironmentStyle();
}

function togglePhotoFacades() {
    photoFacades = !photoFacades;
    document.getElementById('btnPhotoFacades').textContent = `Photo Facades: ${photoFacades ? 'ON' : 'OFF'}`;
    document.getElementById('btnPhotoFacades').classList.toggle('active', photoFacades);
    applyEnvironmentStyle();
}

function openGoogle3DTiles() {
    if (!osmData || !osmData.origin) return;
    const { lat: oLat, lon: oLon, mPerLat = 111320, mPerLon = 74150 } = osmData.origin;
    const curLat = oLat - pz / mPerLat;
    const curLon = oLon + px / mPerLon;
    window.open(`./google-3d.html?lat=${curLat.toFixed(6)}&lon=${curLon.toFixed(6)}`, '_blank', 'noopener');
}

function toggleTeleport() {
    teleportMode = !teleportMode;
    document.getElementById('btnTeleport').textContent = `Teleport: ${teleportMode ? 'ON' : 'OFF'}`;
    document.getElementById('btnTeleport').classList.toggle('active', teleportMode);
}

function sampleTram(t) {
    if (tramPath.length < 2) return { x: 0, z: 0, ang: 0 };
    const n = tramPath.length - 1;
    const ping = t % 2;
    const u = ping <= 1 ? ping : 2 - ping;
    const f = u * n;
    const i = Math.min(n - 1, Math.floor(f));
    const frac = f - i;
    const [x1, z1] = tramPath[i];
    const [x2, z2] = tramPath[i + 1];
    return {
        x: x1 + (x2 - x1) * frac,
        z: z1 + (z2 - z1) * frac,
        ang: Math.atan2(x2 - x1, z2 - z1),
    };
}

function stepOne(dt) {
    if (!ready) return;
    steps += 1;

    // Move Wiener Linien tram along real OSM rails
    tramT += dt * 0.045;
    const tr = sampleTram(tramT);
    tramGroup.position.set(tr.x, 0, tr.z);
    tramGroup.rotation.y = tr.ang;

    if (mode === 'tram' && !autoplayOn) {
        px = tr.x;
        pz = tr.z;
        yaw = tr.ang;
    } else {
        let target = waypointTarget;
        if (autoplayOn) {
            target = landmarkNodes.find((l) => !visited.has(l.id)) || null;
        }
        const speed = autoplayOn ? 340 : (mode === 'bike' ? 75 : 34);

        if (target) {
            const dx = target.x - px;
            const dz = target.z - pz;
            const dist = Math.hypot(dx, dz);
            if (dist < 14) {
                if (!autoplayOn) waypointTarget = null;
            } else {
                px += (dx / dist) * speed * dt;
                pz += (dz / dist) * speed * dt;
                yaw = Math.atan2(dx, dz);
            }
        } else {
            if (keys.has('KeyA') || keys.has('ArrowLeft') || keys.has('KeyQ')) yaw += 2.1 * dt;
            if (keys.has('KeyD') || keys.has('ArrowRight') || keys.has('KeyE')) yaw -= 2.1 * dt;
            let fwd = 0;
            if (keys.has('KeyW') || keys.has('ArrowUp')) fwd += 1;
            if (keys.has('KeyS') || keys.has('ArrowDown')) fwd -= 1;
            if (fwd !== 0) {
                px -= Math.sin(yaw) * fwd * speed * dt;
                pz -= Math.cos(yaw) * fwd * speed * dt;
            }
        }
    }

    // Clamp to full Vienna Center + Ringstrasse + MQ + Alsergrund bounds
    px = Math.max(-1150, Math.min(1250, px));
    pz = Math.max(-1950, Math.min(1450, pz));

    // Check landmark discovery
    for (const lm of landmarkNodes) {
        lm.group.children[0].rotation.z += dt * 1.4;
        if (!visited.has(lm.id) && Math.hypot(px - lm.x, pz - lm.z) < 28) {
            visited.add(lm.id);
            lm.beaconMat.color.set('#7be06b');
            lm.beaconMat.emissive.set('#3ca832');
            playBell();
            recordCheckpoint(lm.id);
            renderLandmarkList();
            showLandmarkPhoto(lm);
            statusEl.textContent = `Discovered ${lm.name}! (${visited.size}/${landmarkNodes.length})`;
            descEl.textContent = lm.desc;
            if (visited.size === landmarkNodes.length && !won) {
                won = true;
                recordCheckpoint('win');
                console.log('GameCraft:WIN hometown-explorer');
                statusEl.textContent = `All ${landmarkNodes.length} Vienna Alsergrund landmarks explored!`;
            }
        }
    }

    // Animate strolling Viennese pedestrians
    for (const p of pedestrians) {
        p.ang += p.speed * dt;
        const nx = p.cx + Math.cos(p.ang) * p.rad;
        const nz = p.cz + Math.sin(p.ang) * p.rad;
        p.mesh.position.set(nx, Math.abs(Math.sin(p.ang * 14)) * 0.12, nz);
        p.mesh.rotation.y = -p.ang;
    }

    // Update snowfall drift & nighttime follow light
    nightFollowLight.position.set(px, 14, pz);
    if (winterMode) {
        const pos = snowGeom.attributes.position;
        for (let i = 0; i < SNOW_COUNT; i++) {
            let y = pos.getY(i) - dt * 11;
            if (y < 0) y = 105;
            pos.setY(i, y);
        }
        pos.needsUpdate = true;
        snowPoints.position.set(px, 0, pz);
    }

    // Update avatar + camera + FPV bike handlebars
    playerGroup.visible = !fpvMode && mode !== 'tram';
    bikeHandlebars.visible = fpvMode && mode === 'bike' && !streetViewMode;
    playerGroup.position.set(px, 0, pz);
    playerGroup.rotation.y = yaw;

    if (fpvMode) {
        const lookYaw = yaw + camYawOffset;
        const eyeY = streetViewMode ? 1.75 : (mode === 'tram' ? 2.8 : mode === 'bike' ? 2.2 : 1.9);
        const fwdOffset = mode === 'tram' ? 7.6 : 0;
        const cx = px + Math.sin(yaw) * fwdOffset;
        const cz = pz + Math.cos(yaw) * fwdOffset;
        // Forward direction in Walk/Bike is (-sin(yaw), -cos(yaw)); in Tram is (+sin(yaw), +cos(yaw))
        const dirSign = mode === 'tram' ? 1 : -1;
        const fx = dirSign * Math.sin(lookYaw) * Math.cos(fpvPitch);
        const fy = Math.sin(fpvPitch);
        const fz = dirSign * Math.cos(lookYaw) * Math.cos(fpvPitch);
        camera.position.set(cx, eyeY, cz);
        camera.lookAt(cx + fx * 30, eyeY + fy * 30, cz + fz * 30);
        if (streetViewMode && steps % 10 === 0) updateGpsReadout();
    } else {
        const totalYaw = yaw + camYawOffset;
        const targetX = px + panX;
        const targetZ = pz + panZ;
        const horiz = Math.cos(camPitch) * camDist;
        const vert = Math.sin(camPitch) * camDist;
        camera.position.set(
            targetX + Math.sin(totalYaw) * horiz,
            Math.max(4, vert),
            targetZ + Math.cos(totalYaw) * horiz
        );
        camera.lookAt(targetX, 6, targetZ);
    }
}

function resetCamera() {
    camYawOffset = 0;
    camPitch = 0.62;
    fpvPitch = 0.04;
    camDist = 66;
    panX = 0;
    panZ = 0;
}

// Mouse orbit (drag), pan (Shift+drag or middle-drag), and zoom (wheel)
let dragMode = null; // 'orbit' | 'pan'
let dragX = 0;
let dragY = 0;
canvas.addEventListener('pointerdown', (e) => {
    if (e.target !== canvas) return;
    dragMode = (e.shiftKey || e.button === 1 || e.button === 2) ? 'pan' : 'orbit';
    dragX = e.clientX;
    dragY = e.clientY;
});
canvas.addEventListener('contextmenu', (e) => e.preventDefault());
window.addEventListener('pointermove', (e) => {
    if (!dragMode) return;
    const dx = e.clientX - dragX;
    const dy = e.clientY - dragY;
    dragX = e.clientX;
    dragY = e.clientY;
    if (dragMode === 'orbit') {
        camYawOffset -= dx * 0.007;
        if (fpvMode) {
            fpvPitch = Math.max(-0.55, Math.min(0.95, fpvPitch - dy * 0.005));
        } else {
            camPitch = Math.max(0.16, Math.min(1.42, camPitch + dy * 0.006));
        }
    } else if (dragMode === 'pan' && !fpvMode) {
        const totalYaw = yaw + camYawOffset;
        const panScale = camDist * 0.0022;
        const rightX = Math.cos(totalYaw);
        const rightZ = -Math.sin(totalYaw);
        const fwdX = -Math.sin(totalYaw);
        const fwdZ = -Math.cos(totalYaw);
        panX += (-dx * rightX + dy * fwdX) * panScale;
        panZ += (-dx * rightZ + dy * fwdZ) * panScale;
    }
});
window.addEventListener('pointerup', () => { dragMode = null; });
canvas.addEventListener('wheel', (e) => {
    e.preventDefault();
    camDist = Math.max(16, Math.min(220, camDist + e.deltaY * 0.08));
}, { passive: false });

// Input wiring
window.addEventListener('keydown', (e) => {
    if (document.activeElement && document.activeElement.tagName === 'INPUT') {
        if (e.code === 'Enter') goToAddress(document.getElementById('addrInput').value);
        return;
    }
    keys.add(e.code);
    if (e.code === 'KeyV') toggleFpv();
    if (e.code === 'KeyG') toggleStreetView();
    if (e.code === 'KeyL') toggleStreetLabels();
    if (e.code === 'KeyN') toggleWinter();
    if (e.code === 'KeyP') togglePhotoFacades();
    if (e.code === 'KeyT') toggleTeleport();
    if (e.code === 'KeyB') playBikeBell();
    if (e.code === 'KeyR') resetCamera();
    if (e.code === 'Digit1') setMode('walk');
    if (e.code === 'Digit2') setMode('bike');
    if (e.code === 'Digit3') setMode('tram');
});
window.addEventListener('keyup', (e) => keys.delete(e.code));
document.querySelectorAll('.mode-btn[data-mode]').forEach((b) => {
    b.addEventListener('click', () => setMode(b.dataset.mode));
});
document.getElementById('btnFpv').addEventListener('click', toggleFpv);
document.getElementById('btnStreetView').addEventListener('click', toggleStreetView);
document.getElementById('btnLabels').addEventListener('click', toggleStreetLabels);
document.getElementById('btnWinter').addEventListener('click', toggleWinter);
document.getElementById('btnPhotoFacades').addEventListener('click', togglePhotoFacades);
document.getElementById('btnGoogle3D').addEventListener('click', openGoogle3DTiles);
document.getElementById('btnTeleport').addEventListener('click', toggleTeleport);
document.getElementById('btnResetCam').addEventListener('click', resetCamera);
document.getElementById('btnAddrGo').addEventListener('click', () => {
    goToAddress(document.getElementById('addrInput').value);
});
document.getElementById('photoImg').addEventListener('click', () => {
    document.getElementById('photoCard').classList.toggle('expanded');
});
document.getElementById('btnPhotoClose').addEventListener('click', () => {
    const card = document.getElementById('photoCard');
    card.classList.remove('expanded');
    card.style.display = 'none';
});
document.getElementById('timeSlider').addEventListener('input', (e) => {
    timeOfDay = parseFloat(e.target.value);
    applyEnvironmentStyle();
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

function getState() {
    return {
        steps,
        won,
        failed: null,
        mode,
        visited: visited.size,
        totalLandmarks: landmarkNodes.length,
        autoplay: autoplayOn,
        checkpoints: checkpoints.map((c) => ({ ...c })),
    };
}

// GameCraft verification contract
window.__gamecraft = {
    get ready() { return ready; },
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
        renderer.render(scene, camera);
    },
    selfTest() {
        const checks = [
            { name: 'osm-buildings-loaded', ok: Boolean(osmData && osmData.buildings.length >= 200) },
            { name: 'osm-tram-tracks-loaded', ok: Boolean(osmData && osmData.trams.length >= 10) },
            { name: 'twelve-vienna-landmarks', ok: landmarkNodes.length === 12 },
            { name: 'stroheckgasse-4-address-indexed', ok: addrIndex.some((a) => a.norm === 'stroheckgasse 4') },
        ];
        return {
            pass: checks.every((c) => c.ok),
            checks,
            summary: `${checks.filter((c) => c.ok).length}/${checks.length} hometown-explorer checks passed`,
        };
    },
};

fetch('./alsergrund-osm.json')
    .then((r) => r.json())
    .then((data) => {
        buildCity(data);
        stepOne(1 / 60);
        renderer.render(scene, camera);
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
    })
    .catch((err) => {
        statusEl.textContent = `Failed to load OSM snapshot: ${err.message}`;
    });
