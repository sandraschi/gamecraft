// Procedural Viennese Gruenderzeit architecture textures, pitched roofs, claymation materials, and Alsergrund landmarks.
import * as THREE from 'three';
import { clay } from 'claymation';

const FACADE_PALETTES = [
    { wall: '#f2e3b6', trim: '#faf5e6', base: '#cfc4b2', roof: '#8f4634', shutter: '#4f6d54', shop: '#3d2c22' }, // Schoenbrunn Yellow
    { wall: '#efe6d5', trim: '#ffffff', base: '#c9c1b4', roof: '#5a5d62', shutter: '#5a6f78', shop: '#2e3a42' }, // Imperial Cream
    { wall: '#e4c2b2', trim: '#f8efe8', base: '#c4b6a8', roof: '#994c38', shutter: '#614a3e', shop: '#472d24' }, // Altrosa Terracotta
    { wall: '#d6dfd0', trim: '#f4f7f2', base: '#bec2b8', roof: '#4e5859', shutter: '#3e5446', shop: '#2b3d32' }, // Viennese Sage
    { wall: '#e9d2aa', trim: '#fbf4e4', base: '#c7bba8', roof: '#864231', shutter: '#6b4f3a', shop: '#3e2d1f' }, // Warm Ochre
    { wall: '#ddd7ce', trim: '#f5f3ef', base: '#b8b3aa', roof: '#545860', shutter: '#4b5563', shop: '#2d3138' }, // Limestone
];

// Deterministic PRNG for consistent window lights and facade details
function mulberry32(seed) {
    let a = seed >>> 0;
    return () => {
        a |= 0;
        a = (a + 0x6d2b79f5) | 0;
        let t = Math.imul(a ^ (a >>> 15), 1 | a);
        t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
        return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
}

function makeFacadeTextures(pal, seed) {
    const rand = mulberry32(seed);
    const W = 512;
    const H = 512;
    const c = document.createElement('canvas');
    c.width = W;
    c.height = H;
    const ctx = c.getContext('2d');

    const b = document.createElement('canvas');
    b.width = W;
    b.height = H;
    const bctx = b.getContext('2d');

    // Plaster base + subtle noise grain
    ctx.fillStyle = pal.wall;
    ctx.fillRect(0, 0, W, H);
    bctx.fillStyle = '#808080';
    bctx.fillRect(0, 0, W, H);

    // 4 stories in one 512px tile (~14m tall x 14m wide): bottom story = rusticated Erdgeschoss
    const floors = 4;
    const cols = 4;
    const fh = H / floors;
    const cw = W / cols;

    // Ground floor stone rustication (Erdgeschoss)
    const gfY = H - fh;
    ctx.fillStyle = pal.base;
    ctx.fillRect(0, gfY, W, fh);
    bctx.fillStyle = '#a8a8a8';
    bctx.fillRect(0, gfY, W, fh);
    ctx.strokeStyle = 'rgba(60, 52, 44, 0.28)';
    ctx.lineWidth = 2;
    bctx.strokeStyle = '#404040';
    bctx.lineWidth = 3;
    for (let row = 0; row < 5; row++) {
        const y = gfY + row * (fh / 5);
        ctx.beginPath(); ctx.moveTo(0, y); ctx.lineTo(W, y); ctx.stroke();
        bctx.beginPath(); bctx.moveTo(0, y); bctx.lineTo(W, y); bctx.stroke();
    }

    // Ground floor Haustor (arched wooden gate) + cafe/shopfront windows
    for (let col = 0; col < cols; col++) {
        const x = col * cw;
        const pad = 16;
        if (col === 1) {
            // Arched Viennese carriage gate (Haustor)
            ctx.fillStyle = '#4a3525';
            ctx.beginPath();
            ctx.roundRect(x + pad, gfY + 22, cw - pad * 2, fh - 22, [34, 34, 0, 0]);
            ctx.fill();
            ctx.strokeStyle = pal.trim;
            ctx.lineWidth = 4;
            ctx.stroke();
            bctx.fillStyle = '#383838';
            bctx.fillRect(x + pad, gfY + 22, cw - pad * 2, fh - 22);
        } else {
            // Warm lit shopfront window + striped awning
            ctx.fillStyle = pal.shop;
            ctx.fillRect(x + pad, gfY + 26, cw - pad * 2, fh - 38);
            const warmGrad = ctx.createLinearGradient(0, gfY + 26, 0, H - 12);
            warmGrad.addColorStop(0, '#5a6e7d');
            warmGrad.addColorStop(0.55, '#c9a675');
            warmGrad.addColorStop(1, '#7a5c40');
            ctx.fillStyle = warmGrad;
            ctx.fillRect(x + pad + 5, gfY + 32, cw - pad * 2 - 10, fh - 48);
            // Awning
            ctx.fillStyle = col % 2 === 0 ? '#9c362e' : '#355c44';
            ctx.fillRect(x + pad - 4, gfY + 20, cw - pad * 2 + 8, 12);
            ctx.fillStyle = '#f8f2e6';
            for (let s = 0; s < 5; s++) {
                ctx.fillRect(x + pad + s * 18, gfY + 20, 8, 12);
            }
        }
    }

    // Upper stories: Kastenfenster windows with pediments, white frames, sills & stringcourses
    for (let fl = 0; fl < floors - 1; fl++) {
        const y0 = fl * fh;
        // Horizontal stucco stringcourse (Gesims)
        ctx.fillStyle = pal.trim;
        ctx.fillRect(0, y0, W, 9);
        ctx.fillStyle = 'rgba(40, 32, 24, 0.22)';
        ctx.fillRect(0, y0 + 9, W, 4);
        bctx.fillStyle = '#d8d8d8';
        bctx.fillRect(0, y0, W, 10);

        for (let col = 0; col < cols; col++) {
            const cx = col * cw + cw * 0.5;
            const winW = 52;
            const winH = 74;
            const wx = cx - winW * 0.5;
            const wy = y0 + 28;

            // Decorative pediment / cornice cap above window
            ctx.fillStyle = pal.trim;
            ctx.fillRect(wx - 8, wy - 12, winW + 16, 8);
            ctx.fillStyle = 'rgba(40, 30, 20, 0.2)';
            ctx.fillRect(wx - 6, wy - 4, winW + 12, 4);
            bctx.fillStyle = '#e0e0e0';
            bctx.fillRect(wx - 8, wy - 12, winW + 16, 8);

            // Recessed window reveal
            ctx.fillStyle = '#3a342e';
            ctx.fillRect(wx - 3, wy - 2, winW + 6, winH + 4);
            bctx.fillStyle = '#262626';
            bctx.fillRect(wx, wy, winW, winH);

            // Glass with sky reflection or cozy warm interior light
            const lit = rand() < 0.26;
            const g = ctx.createLinearGradient(wx, wy, wx, wy + winH);
            if (lit) {
                g.addColorStop(0, '#f0ce89');
                g.addColorStop(1, '#c48f4d');
            } else {
                g.addColorStop(0, '#44586c');
                g.addColorStop(0.55, '#6d8499');
                g.addColorStop(1, '#2b3845');
            }
            ctx.fillStyle = g;
            ctx.fillRect(wx, wy, winW, winH);

            // White Viennese Kastenfenster casement mullions
            ctx.strokeStyle = '#f5f2eb';
            ctx.lineWidth = 3;
            ctx.strokeRect(wx + 2, wy + 2, winW - 4, winH - 4);
            ctx.beginPath();
            ctx.moveTo(cx, wy + 2); ctx.lineTo(cx, wy + winH - 2);
            ctx.moveTo(wx + 2, wy + winH * 0.34); ctx.lineTo(wx + winW - 2, wy + winH * 0.34);
            ctx.stroke();

            // Window sill
            ctx.fillStyle = pal.trim;
            ctx.fillRect(wx - 7, wy + winH + 2, winW + 14, 7);
            bctx.fillStyle = '#d4d4d4';
            bctx.fillRect(wx - 7, wy + winH + 2, winW + 14, 7);
        }
    }

    // Subtle vertical pilasters at edges
    ctx.fillStyle = 'rgba(255, 252, 245, 0.22)';
    ctx.fillRect(0, 0, 8, gfY);
    ctx.fillRect(W - 8, 0, 8, gfY);

    const map = new THREE.CanvasTexture(c);
    map.wrapS = THREE.RepeatWrapping;
    map.wrapT = THREE.RepeatWrapping;
    map.colorSpace = THREE.SRGBColorSpace;
    map.anisotropy = 4;

    const bump = new THREE.CanvasTexture(b);
    bump.wrapS = THREE.RepeatWrapping;
    bump.wrapT = THREE.RepeatWrapping;

    return { map, bump };
}

function makeRoofTexture(colorHex) {
    const c = document.createElement('canvas');
    c.width = 256;
    c.height = 256;
    const ctx = c.getContext('2d');
    ctx.fillStyle = colorHex;
    ctx.fillRect(0, 0, 256, 256);
    ctx.strokeStyle = 'rgba(20, 15, 12, 0.25)';
    ctx.lineWidth = 2;
    for (let y = 0; y < 256; y += 16) {
        ctx.beginPath(); ctx.moveTo(0, y); ctx.lineTo(256, y); ctx.stroke();
        const off = (y / 16) % 2 === 0 ? 0 : 12;
        for (let x = off; x < 256; x += 24) {
            ctx.beginPath(); ctx.moveTo(x, y); ctx.lineTo(x, y + 16); ctx.stroke();
        }
    }
    const tex = new THREE.CanvasTexture(c);
    tex.wrapS = THREE.RepeatWrapping;
    tex.wrapT = THREE.RepeatWrapping;
    tex.colorSpace = THREE.SRGBColorSpace;
    return tex;
}

export function createBuildingMaterials() {
    return FACADE_PALETTES.map((pal, idx) => {
        const { map, bump } = makeFacadeTextures(pal, 1090 + idx * 77);
        const roofMap = makeRoofTexture(pal.roof);
        const wallMat = new THREE.MeshStandardMaterial({
            map,
            bumpMap: bump,
            bumpScale: 0.28,
            roughness: 0.78,
            metalness: 0.04,
        });
        const roofMat = new THREE.MeshStandardMaterial({
            map: roofMap,
            roughness: 0.85,
            metalness: 0.08,
        });
        // Authentic claymation plasticine materials with thumbprints + 12fps vertex boil
        const clayWallMat = clay('#ffffff', {
            detail: 1.0,
            prints: 0.85,
            boil: 0.12,
            shine: 0.28,
            scale: 0.18,
            offset: idx * 3.7,
        });
        clayWallMat.map = map;
        clayWallMat.needsUpdate = true;

        const clayRoofMat = clay(pal.roof, {
            detail: 1.0,
            prints: 0.85,
            boil: 0.1,
            shine: 0.24,
            scale: 0.18,
            offset: idx * 5.3,
        });
        return { wallMat, roofMat, clayWallMat, clayRoofMat, pal };
    });
}

// World-scale UV generator for ExtrudeGeometry so windows never stretch (1 tile = 14m x 14m)
export const VIENNA_UV_GENERATOR = {
    generateTopUV(_geom, vertices, idxA, idxB, idxC) {
        const s = 1 / 12;
        return [
            new THREE.Vector2(vertices[idxA * 3] * s, vertices[idxA * 3 + 1] * s),
            new THREE.Vector2(vertices[idxB * 3] * s, vertices[idxB * 3 + 1] * s),
            new THREE.Vector2(vertices[idxC * 3] * s, vertices[idxC * 3 + 1] * s),
        ];
    },
    generateSideWallUV(_geom, vertices, idxA, idxB, idxC, idxD) {
        const ax = vertices[idxA * 3], ay = vertices[idxA * 3 + 1], az = vertices[idxA * 3 + 2];
        const bx = vertices[idxB * 3], by = vertices[idxB * 3 + 1], bz = vertices[idxB * 3 + 2];
        const cx = vertices[idxC * 3], cy = vertices[idxC * 3 + 1], cz = vertices[idxC * 3 + 2];
        const dx = vertices[idxD * 3], dy = vertices[idxD * 3 + 1], dz = vertices[idxD * 3 + 2];
        const uScale = 1 / 14;
        const vScale = 1 / 13.6;
        const wallLen = Math.hypot(bx - ax, by - ay);
        return [
            new THREE.Vector2(0, az * vScale),
            new THREE.Vector2(wallLen * uScale, bz * vScale),
            new THREE.Vector2(wallLen * uScale, cz * vScale),
            new THREE.Vector2(0, dz * vScale),
        ];
    },
};

// Detailed multi-canopy Viennese park tree
export function buildParkTree() {
    const g = new THREE.Group();
    const trunk = new THREE.Mesh(
        new THREE.CylinderGeometry(0.35, 0.55, 3.6, 7),
        new THREE.MeshStandardMaterial({ color: '#5c4332', roughness: 0.92 })
    );
    trunk.position.y = 1.8;
    trunk.castShadow = true;
    const leafMat = new THREE.MeshStandardMaterial({ color: '#477a3f', roughness: 0.88 });
    const leafLight = new THREE.MeshStandardMaterial({ color: '#5c944c', roughness: 0.86 });
    const c1 = new THREE.Mesh(new THREE.IcosahedronGeometry(2.6, 1), leafMat);
    c1.position.set(0, 4.8, 0);
    c1.castShadow = true;
    const c2 = new THREE.Mesh(new THREE.IcosahedronGeometry(1.9, 1), leafLight);
    c2.position.set(1.3, 5.6, 0.6);
    const c3 = new THREE.Mesh(new THREE.IcosahedronGeometry(1.7, 1), leafMat);
    c3.position.set(-1.2, 5.2, -0.7);
    g.add(trunk, c1, c2, c3);
    return g;
}

// Hero landmark sculptures for Alsergrund
export function buildVotivkirche() {
    const g = new THREE.Group();
    const stone = new THREE.MeshStandardMaterial({ color: '#e8e0cf', roughness: 0.78 });
    const roof = new THREE.MeshStandardMaterial({ color: '#4c5e56', roughness: 0.75 });
    const rose = new THREE.MeshStandardMaterial({ color: '#3b4e6b', emissive: '#6e8bb5', emissiveIntensity: 0.4 });

    const nave = new THREE.Mesh(new THREE.BoxGeometry(20, 22, 42), stone);
    nave.position.set(0, 11, 0);
    nave.castShadow = true;
    const pitchedRoof = new THREE.Mesh(new THREE.ConeGeometry(16, 11, 4), roof);
    pitchedRoof.rotation.y = Math.PI / 4;
    pitchedRoof.scale.set(1, 1, 2.0);
    pitchedRoof.position.set(0, 27, 0);

    const roseWin = new THREE.Mesh(new THREE.CylinderGeometry(3.8, 3.8, 0.8, 18), rose);
    roseWin.rotation.x = Math.PI / 2;
    roseWin.position.set(0, 15, 21.1);

    g.add(nave, pitchedRoof, roseWin);

    for (const dx of [-7.5, 7.5]) {
        const base = new THREE.Mesh(new THREE.BoxGeometry(6.2, 34, 6.2), stone);
        base.position.set(dx, 17, 18);
        base.castShadow = true;
        const spire = new THREE.Mesh(new THREE.ConeGeometry(3.4, 38, 8), stone);
        spire.position.set(dx, 53, 18);
        spire.castShadow = true;
        g.add(base, spire);
    }
    return g;
}

export function buildStrudlhofstiege() {
    const g = new THREE.Group();
    const stone = new THREE.MeshStandardMaterial({ color: '#d8ceb8', roughness: 0.85 });
    const rail = new THREE.MeshStandardMaterial({ color: '#2f6a4f', roughness: 0.45, metalness: 0.35 });
    const lamp = new THREE.MeshStandardMaterial({ color: '#fff3c4', emissive: '#ffd266', emissiveIntensity: 1.5 });

    for (let i = 0; i < 6; i++) {
        const step = new THREE.Mesh(new THREE.BoxGeometry(10 - i * 0.4, 0.9, 2.4), stone);
        step.position.set(0, 0.45 + i * 0.9, -i * 2.0);
        step.receiveShadow = true;
        g.add(step);
    }
    const landing = new THREE.Mesh(new THREE.CylinderGeometry(5.2, 5.5, 5.4, 16), stone);
    landing.position.set(0, 2.7, -12.5);
    g.add(landing);

    for (const sx of [-4.6, 4.6]) {
        const bal = new THREE.Mesh(new THREE.BoxGeometry(0.35, 1.2, 12.5), rail);
        bal.position.set(sx, 3.6, -5.5);
        bal.rotation.x = 0.38;
        const post = new THREE.Mesh(new THREE.CylinderGeometry(0.18, 0.24, 3.2, 8), rail);
        post.position.set(sx, 7.0, -11.5);
        const bulb = new THREE.Mesh(new THREE.SphereGeometry(0.42, 10, 8), lamp);
        bulb.position.set(sx, 8.7, -11.5);
        g.add(bal, post, bulb);
    }
    return g;
}
