// Procedural Viennese Gruenderzeit architecture textures, pitched roofs, and Vienna landmarks.
import * as THREE from 'three';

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
    const loader = new THREE.TextureLoader();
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
        const photoTex = loader.load(`./textures/facade-${(idx % 5) + 1}.jpg`);
        photoTex.wrapS = THREE.RepeatWrapping;
        photoTex.wrapT = THREE.RepeatWrapping;
        photoTex.colorSpace = THREE.SRGBColorSpace;
        const photoWallMat = new THREE.MeshStandardMaterial({
            map: photoTex,
            bumpMap: bump,
            bumpScale: 0.18,
            roughness: 0.76,
            metalness: 0.05,
        });
        const roofMat = new THREE.MeshStandardMaterial({
            map: roofMap,
            roughness: 0.85,
            metalness: 0.08,
        });
        return { wallMat, photoWallMat, roofMat, pal };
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

// Detailed multi-branch Viennese linden/chestnut tree (returns foliage meshes for winter snow toggle)
export function buildParkTree(foliageMeshes = null) {
    const g = new THREE.Group();
    const bark = new THREE.MeshStandardMaterial({ color: '#543c2c', roughness: 0.94 });
    const trunk = new THREE.Mesh(new THREE.CylinderGeometry(0.32, 0.56, 4.2, 8), bark);
    trunk.position.y = 2.1;
    trunk.castShadow = true;
    g.add(trunk);

    // 3 angled boughs for a realistic silhouette
    for (let b = 0; b < 3; b++) {
        const ang = (b * Math.PI * 2) / 3 + 0.4;
        const bough = new THREE.Mesh(new THREE.CylinderGeometry(0.14, 0.24, 2.8, 6), bark);
        bough.position.set(Math.cos(ang) * 0.8, 4.1, Math.sin(ang) * 0.8);
        bough.rotation.z = -Math.cos(ang) * 0.55;
        bough.rotation.x = Math.sin(ang) * 0.55;
        g.add(bough);
    }

    const greens = ['#3f6e38', '#4f8543', '#61964f'];
    const clusters = [
        [0, 6.2, 0, 2.5],
        [1.6, 5.5, 0.9, 1.9],
        [-1.5, 5.7, 0.8, 2.0],
        [0.4, 5.4, -1.6, 1.9],
        [-1.1, 6.8, -0.7, 1.65],
        [1.0, 6.9, 0.3, 1.55],
    ];
    clusters.forEach(([x, y, z, r], i) => {
        const col = greens[i % greens.length];
        const mat = new THREE.MeshStandardMaterial({ color: col, roughness: 0.88 });
        const puff = new THREE.Mesh(new THREE.DodecahedronGeometry(r, 1), mat);
        puff.position.set(x, y, z);
        puff.scale.set(1.08, 0.86, 1.05);
        puff.castShadow = i < 2;
        puff.userData.summerColor = col;
        puff.userData.winterColor = i % 2 === 0 ? '#dbe6ef' : '#9fb3a8';
        g.add(puff);
        if (foliageMeshes) foliageMeshes.push(puff);
    });
    return g;
}

// Ornate Viennese street lamp (dark green cast-iron post + glowing amber globe + warm ground pool)
export function buildStreetLamp(lampBulbMat, haloMat) {
    const g = new THREE.Group();
    const poleMat = new THREE.MeshStandardMaterial({ color: '#263830', roughness: 0.55, metalness: 0.45 });
    const base = new THREE.Mesh(new THREE.CylinderGeometry(0.24, 0.36, 1.1, 8), poleMat);
    base.position.y = 0.55;
    const post = new THREE.Mesh(new THREE.CylinderGeometry(0.11, 0.16, 4.8, 8), poleMat);
    post.position.y = 3.4;
    const cap = new THREE.Mesh(new THREE.ConeGeometry(0.45, 0.4, 8), poleMat);
    cap.position.y = 6.25;
    const bulb = new THREE.Mesh(new THREE.SphereGeometry(0.32, 10, 8), lampBulbMat);
    bulb.position.y = 5.85;
    const halo = new THREE.Mesh(new THREE.CircleGeometry(5.8, 16), haloMat);
    halo.rotation.x = -Math.PI / 2;
    halo.position.y = 0.19;
    g.add(base, post, cap, bulb, halo);
    return g;
}

// Crisp painted street-name decal laid flat on the road surface
export function makeStreetLabelMesh(text, lengthMeters) {
    const c = document.createElement('canvas');
    c.width = 512;
    c.height = 96;
    const ctx = c.getContext('2d');
    ctx.clearRect(0, 0, c.width, c.height);
    ctx.font = '700 44px "Segoe UI", system-ui, sans-serif';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillStyle = 'rgba(18, 20, 24, 0.72)';
    ctx.fillText(text, 258, 51);
    ctx.fillStyle = '#f8f4e6';
    ctx.fillText(text, 256, 48);

    const tex = new THREE.CanvasTexture(c);
    tex.colorSpace = THREE.SRGBColorSpace;
    tex.anisotropy = 4;
    const mat = new THREE.MeshBasicMaterial({
        map: tex,
        transparent: true,
        depthWrite: false,
        polygonOffset: true,
        polygonOffsetFactor: -2,
    });
    const w = Math.min(24, Math.max(12, lengthMeters * 0.75));
    const h = w * (96 / 512);
    const mesh = new THREE.Mesh(new THREE.PlaneGeometry(w, h), mat);
    mesh.rotation.x = -Math.PI / 2;
    return mesh;
}

function makeVotivRoofTexture() {
    const c = document.createElement('canvas');
    c.width = 256;
    c.height = 256;
    const ctx = c.getContext('2d');
    // Famous Viennese glazed diamond roof tiles (green, gold, cream, terracotta)
    ctx.fillStyle = '#3b5748';
    ctx.fillRect(0, 0, 256, 256);
    const cols = ['#4a6e59', '#c8a34e', '#e3d8bf', '#8f4634'];
    const step = 32;
    for (let y = -step; y < 256 + step; y += step) {
        for (let x = -step; x < 256 + step; x += step) {
            ctx.fillStyle = cols[((x + y) / step + 16) % cols.length];
            ctx.beginPath();
            ctx.moveTo(x, y - 12);
            ctx.lineTo(x + 12, y);
            ctx.lineTo(x, y + 12);
            ctx.lineTo(x - 12, y);
            ctx.closePath();
            ctx.fill();
        }
    }
    const tex = new THREE.CanvasTexture(c);
    tex.wrapS = THREE.RepeatWrapping;
    tex.wrapT = THREE.RepeatWrapping;
    tex.repeat.set(4, 6);
    tex.colorSpace = THREE.SRGBColorSpace;
    return tex;
}

function makeGothicWallTexture() {
    const c = document.createElement('canvas');
    c.width = 256;
    c.height = 256;
    const ctx = c.getContext('2d');
    ctx.fillStyle = '#e7dfd0';
    ctx.fillRect(0, 0, 256, 256);
    // Subtle limestone ashlar courses
    ctx.strokeStyle = 'rgba(110, 100, 88, 0.22)';
    ctx.lineWidth = 1.5;
    for (let y = 0; y < 256; y += 16) {
        ctx.beginPath(); ctx.moveTo(0, y); ctx.lineTo(256, y); ctx.stroke();
    }
    // Pointed Gothic stained-glass lancet windows
    for (let col = 0; col < 4; col++) {
        const cx = col * 64 + 32;
        ctx.fillStyle = '#2d3c52';
        ctx.beginPath();
        ctx.moveTo(cx - 14, 210);
        ctx.lineTo(cx - 14, 95);
        ctx.quadraticCurveTo(cx - 14, 52, cx, 36);
        ctx.quadraticCurveTo(cx + 14, 52, cx + 14, 95);
        ctx.lineTo(cx + 14, 210);
        ctx.closePath();
        ctx.fill();
        // Tracery mullion + warm stained-glass glow
        ctx.fillStyle = 'rgba(218, 168, 92, 0.35)';
        ctx.fillRect(cx - 10, 96, 20, 105);
        ctx.strokeStyle = '#dcd3c2';
        ctx.lineWidth = 2.5;
        ctx.stroke();
        ctx.beginPath();
        ctx.moveTo(cx, 54); ctx.lineTo(cx, 210);
        ctx.stroke();
    }
    const tex = new THREE.CanvasTexture(c);
    tex.wrapS = THREE.RepeatWrapping;
    tex.wrapT = THREE.RepeatWrapping;
    tex.repeat.set(3, 1);
    tex.colorSpace = THREE.SRGBColorSpace;
    return tex;
}

// Neo-Gothic Votivkirche (Heinrich von Ferstel, 1879): cruciform nave, transept, apse,
// glazed diamond roof, flying buttresses, rose window, and twin openwork spires.
export function buildVotivkirche() {
    const g = new THREE.Group();
    const stone = new THREE.MeshStandardMaterial({ color: '#e8e0cf', roughness: 0.78 });
    const stoneDark = new THREE.MeshStandardMaterial({ color: '#cfc5b2', roughness: 0.84 });
    const wallMat = new THREE.MeshStandardMaterial({ map: makeGothicWallTexture(), roughness: 0.8 });
    const roofMat = new THREE.MeshStandardMaterial({ map: makeVotivRoofTexture(), roughness: 0.65 });
    const copperMat = new THREE.MeshStandardMaterial({ color: '#4c7c68', roughness: 0.5, metalness: 0.25 });
    const goldMat = new THREE.MeshStandardMaterial({ color: '#f2c85b', metalness: 0.6, roughness: 0.3 });
    const roseMat = new THREE.MeshStandardMaterial({
        color: '#344c72',
        emissive: '#8faee0',
        emissiveIntensity: 0.55,
        roughness: 0.3,
    });

    // Helper: true triangular gable prism roof (width along X, ridge height H, length along Z)
    function makeGableRoof(width, height, length) {
        const s = new THREE.Shape();
        s.moveTo(-width * 0.5, 0);
        s.lineTo(width * 0.5, 0);
        s.lineTo(0, height);
        s.closePath();
        const geom = new THREE.ExtrudeGeometry(s, { depth: length, bevelEnabled: false });
        geom.translate(0, 0, -length * 0.5);
        return new THREE.Mesh(geom, roofMat);
    }

    const boxWalls = [wallMat, wallMat, stone, stone, wallMat, wallMat];

    // Stepped granite plinth
    const plinth = new THREE.Mesh(new THREE.BoxGeometry(36, 1.4, 56), stoneDark);
    plinth.position.set(0, 0.7, 0);
    plinth.receiveShadow = true;
    g.add(plinth);

    // Main nave + lower side aisles (Gothic lancets on vertical walls only, plain stone caps)
    const nave = new THREE.Mesh(new THREE.BoxGeometry(15, 22, 46), boxWalls);
    nave.position.set(0, 12, 0);
    nave.castShadow = true;
    g.add(nave);

    for (const sx of [-10.5, 10.5]) {
        const aisle = new THREE.Mesh(new THREE.BoxGeometry(6.5, 12, 42), boxWalls);
        aisle.position.set(sx, 7, 1);
        aisle.castShadow = true;
        g.add(aisle);
    }

    // Crisp pitched diamond-tile nave gable roof
    const naveRoof = makeGableRoof(16.2, 9.5, 46.5);
    naveRoof.position.set(0, 23, 0);
    g.add(naveRoof);

    // Transept (cross arm) + crisp pitched gable roof
    const transept = new THREE.Mesh(new THREE.BoxGeometry(34, 21, 13), boxWalls);
    transept.position.set(0, 11.5, -5);
    transept.castShadow = true;
    g.add(transept);

    const trRoof = makeGableRoof(14.2, 8.5, 34.6);
    trRoof.rotation.y = Math.PI / 2;
    trRoof.position.set(0, 22, -5);
    g.add(trRoof);

    // Semi-octagonal apse (choir) at north end
    const apse = new THREE.Mesh(new THREE.CylinderGeometry(8.2, 8.6, 19, 8), wallMat);
    apse.position.set(0, 10.5, -23.5);
    const apseRoof = new THREE.Mesh(new THREE.ConeGeometry(8.5, 8.5, 8), roofMat);
    apseRoof.position.set(0, 24.2, -23.5);
    g.add(apse, apseRoof);

    // Copper crossing fleche (Dachreiter)
    const fleche = new THREE.Mesh(new THREE.ConeGeometry(1.4, 15, 8), copperMat);
    fleche.position.set(0, 35.5, -5);
    g.add(fleche);

    // Flying buttresses & pinnacles along both nave flanks
    for (const sx of [-1, 1]) {
        for (let z = -16; z <= 14; z += 7.5) {
            if (Math.abs(z + 5) < 5) continue;
            const pier = new THREE.Mesh(new THREE.BoxGeometry(1.8, 17, 1.8), stone);
            pier.position.set(sx * 13.8, 9.5, z);
            const pinnacle = new THREE.Mesh(new THREE.ConeGeometry(1.1, 4.5, 4), stone);
            pinnacle.position.set(sx * 13.8, 20.2, z);
            const flyer = new THREE.Mesh(new THREE.BoxGeometry(6.5, 1.2, 0.9), stone);
            flyer.position.set(sx * 10.4, 15.8, z);
            flyer.rotation.z = sx * 0.42;
            g.add(pier, pinnacle, flyer);
        }
    }

    // Grand entrance facade (south): 3 wimperg gables + stained-glass rose window with tracery
    for (const px of [-6.8, 0, 6.8]) {
        const portal = new THREE.Mesh(new THREE.BoxGeometry(px === 0 ? 5.6 : 4.2, 8.5, 2.2), stoneDark);
        portal.position.set(px, 5.2, 23.6);
        const wimperg = new THREE.Mesh(new THREE.ConeGeometry(px === 0 ? 4.2 : 3.1, 6.2, 4), stone);
        wimperg.rotation.y = Math.PI / 4;
        wimperg.position.set(px, 12.2, 23.8);
        g.add(portal, wimperg);
    }

    const roseFrame = new THREE.Mesh(new THREE.TorusGeometry(4.2, 0.55, 8, 24), stone);
    roseFrame.position.set(0, 17.8, 23.4);
    const roseGlass = new THREE.Mesh(new THREE.CylinderGeometry(4.0, 4.0, 0.5, 24), roseMat);
    roseGlass.rotation.x = Math.PI / 2;
    roseGlass.position.set(0, 17.8, 23.2);
    g.add(roseFrame, roseGlass);
    for (let s = 0; s < 6; s++) {
        const spoke = new THREE.Mesh(new THREE.BoxGeometry(0.24, 7.8, 0.4), stone);
        spoke.rotation.z = (s * Math.PI) / 6;
        spoke.position.set(0, 17.8, 23.5);
        g.add(spoke);
    }

    // Iconic Twin Openwork Neo-Gothic Spires (99m-proportioned twin towers)
    for (const dx of [-8.8, 8.8]) {
        const tBase = new THREE.Mesh(new THREE.BoxGeometry(7.6, 26, 7.6), boxWalls);
        tBase.position.set(dx, 14, 20.2);
        tBase.castShadow = true;

        const belfry = new THREE.Mesh(new THREE.BoxGeometry(6.4, 14, 6.4), stone);
        belfry.position.set(dx, 34, 20.2);
        belfry.castShadow = true;

        const octDrum = new THREE.Mesh(new THREE.CylinderGeometry(3.2, 3.6, 10, 8), stone);
        octDrum.position.set(dx, 46, 20.2);
        octDrum.castShadow = true;

        // Openwork needle spire (faceted stone + subtle darker lancet ribs)
        const spire = new THREE.Mesh(new THREE.ConeGeometry(3.2, 32, 8), stone);
        spire.position.set(dx, 67, 20.2);
        spire.castShadow = true;

        const finial = new THREE.Mesh(new THREE.BoxGeometry(0.45, 3.6, 0.45), goldMat);
        finial.position.set(dx, 84.5, 20.2);
        const crossBar = new THREE.Mesh(new THREE.BoxGeometry(2.0, 0.45, 0.45), goldMat);
        crossBar.position.set(dx, 85.2, 20.2);

        g.add(tBase, belfry, octDrum, spire, finial, crossBar);

        // 4 corner pinnacles around each tower transition
        for (const cx of [-3.3, 3.3]) {
            for (const cz of [-3.3, 3.3]) {
                const pin = new THREE.Mesh(new THREE.ConeGeometry(0.85, 7.5, 4), stone);
                pin.position.set(dx + cx, 44.5, 20.2 + cz);
                g.add(pin);
            }
        }
    }
    return g;
}

// Stephansdom (St. Stephen's Cathedral): iconic 136m Steffl south tower, copper-domed north tower, chevron roof
export function buildStephansdom() {
    const g = new THREE.Group();
    const stone = new THREE.MeshStandardMaterial({ color: '#ddd5c5', roughness: 0.8 });
    const wallMat = new THREE.MeshStandardMaterial({ map: makeGothicWallTexture(), roughness: 0.82 });
    const roofMat = new THREE.MeshStandardMaterial({ map: makeVotivRoofTexture(), roughness: 0.65 });
    const copper = new THREE.MeshStandardMaterial({ color: '#4d7f6a', roughness: 0.45, metalness: 0.25 });
    const gold = new THREE.MeshStandardMaterial({ color: '#f2c85b', metalness: 0.6, roughness: 0.3 });
    const boxWalls = [wallMat, wallMat, stone, stone, wallMat, wallMat];

    // Nave (oriented E-W)
    const nave = new THREE.Mesh(new THREE.BoxGeometry(58, 22, 26), boxWalls);
    nave.position.set(0, 11, 0);
    nave.castShadow = true;
    g.add(nave);

    // Steep iconic glazed roof
    const s = new THREE.Shape();
    s.moveTo(-14, 0);
    s.lineTo(14, 0);
    s.lineTo(0, 18);
    s.closePath();
    const rGeom = new THREE.ExtrudeGeometry(s, { depth: 59, bevelEnabled: false });
    rGeom.rotateY(Math.PI / 2);
    rGeom.translate(-29.5, 22, 0);
    const roof = new THREE.Mesh(rGeom, roofMat);
    g.add(roof);

    // Steffl (tall Gothic south tower)
    const sBase = new THREE.Mesh(new THREE.BoxGeometry(11, 46, 11), boxWalls);
    sBase.position.set(6, 23, 15);
    sBase.castShadow = true;
    const sOct = new THREE.Mesh(new THREE.CylinderGeometry(4.6, 5.2, 18, 8), stone);
    sOct.position.set(6, 55, 15);
    const sSpire = new THREE.Mesh(new THREE.ConeGeometry(4.6, 46, 8), stone);
    sSpire.position.set(6, 87, 15);
    sSpire.castShadow = true;
    const cross = new THREE.Mesh(new THREE.BoxGeometry(0.6, 4.5, 0.6), gold);
    cross.position.set(6, 111.5, 15);
    g.add(sBase, sOct, sSpire, cross);

    // North tower (shorter, Renaissance copper dome)
    const nBase = new THREE.Mesh(new THREE.BoxGeometry(10, 38, 10), boxWalls);
    nBase.position.set(6, 19, -15);
    const nDome = new THREE.Mesh(new THREE.SphereGeometry(5.2, 14, 10), copper);
    nDome.scale.set(1, 1.25, 1);
    nDome.position.set(6, 41, -15);
    g.add(nBase, nDome);
    return g;
}

// Wiener Rathaus (Neo-Gothic City Hall with central spire + 4 flanking turrets)
export function buildRathaus() {
    const g = new THREE.Group();
    const stone = new THREE.MeshStandardMaterial({ color: '#e3dac8', roughness: 0.8 });
    const roof = new THREE.MeshStandardMaterial({ color: '#4c545c', roughness: 0.75 });
    const gold = new THREE.MeshStandardMaterial({ color: '#f2c85b', metalness: 0.6, roughness: 0.3 });

    const body = new THREE.Mesh(new THREE.BoxGeometry(58, 22, 46), stone);
    body.position.set(0, 11, 0);
    body.castShadow = true;
    const cap = new THREE.Mesh(new THREE.BoxGeometry(60, 4, 48), roof);
    cap.position.set(0, 24, 0);
    g.add(body, cap);

    // Central clock tower + Rathausmann spire
    const tower = new THREE.Mesh(new THREE.BoxGeometry(10, 44, 10), stone);
    tower.position.set(22, 34, 0);
    tower.castShadow = true;
    const spire = new THREE.Mesh(new THREE.ConeGeometry(4.6, 30, 8), stone);
    spire.position.set(22, 71, 0);
    const finial = new THREE.Mesh(new THREE.SphereGeometry(1.1, 8, 8), gold);
    finial.position.set(22, 87, 0);
    g.add(tower, spire, finial);

    // 4 flanking neo-Gothic turrets
    for (const dz of [-18, -9, 9, 18]) {
        const t = new THREE.Mesh(new THREE.BoxGeometry(5, 32, 5), stone);
        t.position.set(24, 24, dz);
        const ts = new THREE.Mesh(new THREE.ConeGeometry(2.6, 15, 6), stone);
        ts.position.set(24, 47.5, dz);
        g.add(t, ts);
    }
    return g;
}

// Austrian Parliament (Theophil Hansen, 1883): Greek-Revival central temple portico with 8 columns,
// triangular gable pediment, twin symmetrical carriage ramps, recessed side chamber wings with corner
// temple pavilions, and the Pallas Athena fountain on Dr.-Karl-Renner-Ring.
export function buildParlament() {
    const g = new THREE.Group();
    const marble = new THREE.MeshStandardMaterial({ color: '#f1ece0', roughness: 0.7 });
    const marbleDark = new THREE.MeshStandardMaterial({ color: '#d8d0c0', roughness: 0.78 });
    const copper = new THREE.MeshStandardMaterial({ color: '#4d7f6a', roughness: 0.48, metalness: 0.25 });
    const bronze = new THREE.MeshStandardMaterial({ color: '#5c4b34', roughness: 0.45, metalness: 0.65 });
    const gold = new THREE.MeshStandardMaterial({ color: '#f2c85b', metalness: 0.65, roughness: 0.25 });
    const winMat = new THREE.MeshStandardMaterial({ color: '#2b3948', roughness: 0.35 });

    // Helper: true triangular Greek pediment prism
    function makeGreekPediment(spanZ, ridgeH, depthX, mat) {
        const s = new THREE.Shape();
        s.moveTo(-spanZ * 0.5, 0);
        s.lineTo(spanZ * 0.5, 0);
        s.lineTo(0, ridgeH);
        s.closePath();
        const geom = new THREE.ExtrudeGeometry(s, { depth: depthX, bevelEnabled: false });
        geom.rotateY(Math.PI / 2);
        geom.translate(-depthX * 0.5, 0, 0);
        return new THREE.Mesh(geom, mat);
    }

    // 1. Stepped marble podium base (full Greek-Revival temple plinth)
    const podium = new THREE.Mesh(new THREE.BoxGeometry(58, 4.2, 82), marbleDark);
    podium.position.set(-4, 2.1, 0);
    podium.receiveShadow = true;
    g.add(podium);

    // 2. Central Hall of Columns (Saeulenhalle) - recessed behind the grand 8-column portico
    const hall = new THREE.Mesh(new THREE.BoxGeometry(34, 16, 28), marble);
    hall.position.set(-2, 12.2, 0);
    hall.castShadow = true;
    g.add(hall);

    const hallRoof = makeGreekPediment(29, 7.2, 36, copper);
    hallRoof.position.set(-2, 20.2, 0);
    g.add(hallRoof);

    // Grand 8-column Corinthian portico facing the Ringstrasse (+X)
    const entablature = new THREE.Mesh(new THREE.BoxGeometry(7, 2.6, 28), marble);
    entablature.position.set(17.5, 19.0, 0);
    g.add(entablature);

    const frontPediment = makeGreekPediment(28.6, 6.8, 2.2, marble);
    frontPediment.position.set(20.2, 20.2, 0);
    g.add(frontPediment);

    for (let i = 0; i < 8; i++) {
        const cz = -12.25 + i * 3.5;
        const col = new THREE.Mesh(new THREE.CylinderGeometry(0.62, 0.72, 13.5, 12), marble);
        col.position.set(19.5, 10.95, cz);
        col.castShadow = true;
        const cap = new THREE.Mesh(new THREE.BoxGeometry(1.7, 0.7, 1.7), marble);
        cap.position.set(19.5, 17.8, cz);
        g.add(col, cap);
    }

    // 3. Recessed side wings (Nationalrat & Bundesrat) + corner temple pavilions
    for (const side of [-1, 1]) {
        const wing = new THREE.Mesh(new THREE.BoxGeometry(38, 12.5, 22), marble);
        wing.position.set(-8, 10.4, side * 24);
        wing.castShadow = true;
        const wingRoof = new THREE.Mesh(new THREE.BoxGeometry(36, 2.2, 20), copper);
        wingRoof.position.set(-8, 17.8, side * 24);
        g.add(wing, wingRoof);

        // Tall recessed colonnade windows on wing front
        for (let w = 0; w < 4; w++) {
            const win = new THREE.Mesh(new THREE.BoxGeometry(0.4, 6.2, 2.4), winMat);
            win.position.set(11.1, 11.2, side * (16 + w * 4.6));
            g.add(win);
        }

        // Corner Greek temple pavilion at north/south ends with bronze quadriga
        const pav = new THREE.Mesh(new THREE.BoxGeometry(22, 15.5, 16), marble);
        pav.position.set(2, 11.9, side * 36);
        pav.castShadow = true;
        const pavPed = makeGreekPediment(16.6, 4.5, 22.5, marble);
        pavPed.position.set(2, 19.6, side * 36);
        const quadriga = new THREE.Mesh(new THREE.BoxGeometry(3.2, 3.2, 4.8), bronze);
        quadriga.position.set(11.5, 25.0, side * 36);
        g.add(pav, pavPed, quadriga);
    }

    // 4. Sweeping symmetrical carriage ramp (Auffahrtsrampe) climbing up to the portico
    const rampDeck = new THREE.Mesh(new THREE.BoxGeometry(10, 4.2, 44), marbleDark);
    rampDeck.position.set(26, 2.1, 0);
    g.add(rampDeck);
    for (const side of [-1, 1]) {
        const slope = new THREE.Mesh(new THREE.BoxGeometry(9.5, 3.6, 16), marbleDark);
        slope.position.set(26, 1.4, side * 28);
        slope.rotation.x = side * 0.22;
        const tamer = new THREE.Mesh(new THREE.BoxGeometry(2.2, 3.6, 2.2), bronze);
        tamer.position.set(30.5, 5.8, side * 14);
        g.add(slope, tamer);
    }

    // 5. Pallas Athena Fountain (Athenebrunnen) in front on Dr.-Karl-Renner-Ring
    const fPool = new THREE.Mesh(new THREE.CylinderGeometry(7.2, 7.6, 1.2, 18), marbleDark);
    fPool.position.set(42, 0.6, 0);
    const fPed = new THREE.Mesh(new THREE.CylinderGeometry(2.4, 3.4, 5.2, 12), marble);
    fPed.position.set(42, 3.8, 0);
    const athena = new THREE.Mesh(new THREE.CylinderGeometry(0.65, 1.1, 6.2, 10), gold);
    athena.position.set(42, 9.4, 0);
    const spear = new THREE.Mesh(new THREE.CylinderGeometry(0.1, 0.1, 9.0, 6), gold);
    spear.position.set(42.8, 10.6, 0.9);
    g.add(fPool, fPed, athena, spear);

    // Align facing Dr.-Karl-Renner-Ring
    g.rotation.y = 0.22;
    return g;
}

// MuseumsQuartier (MQ): Baroque yellow stables + white Leopold Museum + dark basalt MUMOK + colorful Enzi benches
export function buildMuseumsQuartier() {
    const g = new THREE.Group();
    const baroque = new THREE.MeshStandardMaterial({ color: '#f0dfad', roughness: 0.78 });
    const tileRoof = new THREE.MeshStandardMaterial({ color: '#8f4634', roughness: 0.82 });
    const leopoldMat = new THREE.MeshStandardMaterial({ color: '#f6f3ec', roughness: 0.65 });
    const mumokMat = new THREE.MeshStandardMaterial({ color: '#3b3d42', roughness: 0.72 });

    // Front Baroque Imperial Stables wing
    const front = new THREE.Mesh(new THREE.BoxGeometry(10, 14, 72), baroque);
    front.position.set(26, 7, 0);
    front.castShadow = true;
    const fRoof = new THREE.Mesh(new THREE.BoxGeometry(11, 3.2, 73), tileRoof);
    fRoof.position.set(26, 15.6, 0);
    g.add(front, fRoof);

    // Leopold Museum (iconic bright white limestone cube)
    const leopold = new THREE.Mesh(new THREE.BoxGeometry(28, 20, 24), leopoldMat);
    leopold.position.set(-4, 10, 16);
    leopold.castShadow = true;
    g.add(leopold);

    // MUMOK (iconic dark basalt cube)
    const mumok = new THREE.Mesh(new THREE.BoxGeometry(26, 22, 22), mumokMat);
    mumok.position.set(-4, 11, -16);
    mumok.castShadow = true;
    g.add(mumok);

    // Iconic colorful MQ Enzi courtyard loungers
    const enziColors = ['#e05378', '#42b883', '#f2b84b', '#4d9de0'];
    enziColors.forEach((col, i) => {
        const bench = new THREE.Mesh(
            new THREE.BoxGeometry(3.2, 0.9, 1.8),
            new THREE.MeshStandardMaterial({ color: col, roughness: 0.45 })
        );
        bench.position.set(11, 0.45, -12 + i * 8);
        g.add(bench);
    });
    return g;
}

// Friedensbruecke: strictly OSM length & bearing spanning across the Donaukanal
export function buildFriedensbruecke(meta) {
    const g = new THREE.Group();
    const len = meta.len;
    const stone = new THREE.MeshStandardMaterial({ color: '#c8bfb0', roughness: 0.85 });
    const deckMat = new THREE.MeshStandardMaterial({ color: '#5c5a57', roughness: 0.9 });
    const iron = new THREE.MeshStandardMaterial({ color: '#2b5946', roughness: 0.45, metalness: 0.4 });
    const lamp = new THREE.MeshStandardMaterial({ color: '#fff3c4', emissive: '#ffd266', emissiveIntensity: 1.4 });

    // Span along local Z (26m wide to unify both carriageways + center tram tracks cleanly)
    const deck = new THREE.Mesh(new THREE.BoxGeometry(26, 1.0, len), deckMat);
    deck.position.set(0, 1.4, 0);
    deck.receiveShadow = true;
    g.add(deck);

    for (const sz of [-len * 0.49, len * 0.49]) {
        const pier = new THREE.Mesh(new THREE.BoxGeometry(28, 3.2, 5.5), stone);
        pier.position.set(0, 1.6, sz);
        g.add(pier);
    }
    for (const sx of [-12.7, 12.7]) {
        const girder = new THREE.Mesh(new THREE.BoxGeometry(0.55, 1.35, len), iron);
        girder.position.set(sx, 2.55, 0);
        g.add(girder);
        for (const lz of [-len * 0.3, 0, len * 0.3]) {
            const post = new THREE.Mesh(new THREE.CylinderGeometry(0.14, 0.18, 3.2, 6), iron);
            post.position.set(sx, 4.2, lz);
            const globe = new THREE.Mesh(new THREE.SphereGeometry(0.36, 8, 8), lamp);
            globe.position.set(sx, 6.0, lz);
            g.add(post, globe);
        }
    }
    g.rotation.y = meta.ang;
    return g;
}

// Clean faceless architectural-model / Magritte-style Viennese pedestrian (zero blurry blobs!)
export function buildPedestrian(coatColor) {
    const g = new THREE.Group();
    const coat = new THREE.MeshStandardMaterial({ color: coatColor, roughness: 0.78 });
    const headMat = new THREE.MeshStandardMaterial({ color: '#efe0ce', roughness: 0.62 });
    const body = new THREE.Mesh(new THREE.CapsuleGeometry(0.36, 0.9, 4, 8), coat);
    body.position.y = 0.92;
    body.castShadow = true;
    const head = new THREE.Mesh(new THREE.SphereGeometry(0.28, 10, 8), headMat);
    head.position.y = 1.82;
    g.add(body, head);
    return g;
}

// Detailed 1910 Art Nouveau (Jugendstil) Strudlhofstiege (Johann Theodor Jaeger):
// Lower twin flights, central semicircular wall fountain (Brunnen), middle terrace with
// dark-green wrought-iron Jugendstil balustrades & 6 globe candelabras, upper twin flights,
// oriented strictly along the OSM stair bearing (meta.ang: east/lower -> west/upper Strudlhofgasse).
export function buildStrudlhofstiege(meta) {
    const g = new THREE.Group();
    const stone = new THREE.MeshStandardMaterial({ color: '#ddd3be', roughness: 0.84 });
    const stoneDark = new THREE.MeshStandardMaterial({ color: '#bfb49e', roughness: 0.88 });
    const railMat = new THREE.MeshStandardMaterial({ color: '#245843', roughness: 0.42, metalness: 0.42 });
    const waterMat = new THREE.MeshStandardMaterial({ color: '#3b8ea5', roughness: 0.2, metalness: 0.2 });
    const bronzeMat = new THREE.MeshStandardMaterial({ color: '#5c4b34', roughness: 0.45, metalness: 0.6 });
    const lampMat = new THREE.MeshStandardMaterial({ color: '#fff4cc', emissive: '#ffd266', emissiveIntensity: 1.6 });

    function addCandelabra(x, y, z) {
        const ped = new THREE.Mesh(new THREE.BoxGeometry(0.95, 1.3, 0.95), stoneDark);
        ped.position.set(x, y + 0.65, z);
        const post = new THREE.Mesh(new THREE.CylinderGeometry(0.14, 0.2, 3.4, 8), railMat);
        post.position.set(x, y + 2.9, z);
        const cross = new THREE.Mesh(new THREE.BoxGeometry(1.1, 0.14, 0.14), railMat);
        cross.position.set(x, y + 4.35, z);
        const topGlobe = new THREE.Mesh(new THREE.SphereGeometry(0.38, 10, 8), lampMat);
        topGlobe.position.set(x, y + 4.85, z);
        g.add(ped, post, cross, topGlobe);
        for (const sx of [-0.52, 0.52]) {
            const sideGlobe = new THREE.Mesh(new THREE.SphereGeometry(0.24, 8, 8), lampMat);
            sideGlobe.position.set(x + sx, y + 4.55, z);
            g.add(sideGlobe);
        }
    }

    function addBalustrade(x1, y1, z1, x2, y2, z2) {
        const len = Math.hypot(x2 - x1, z2 - z1);
        const ang = Math.atan2(x2 - x1, z2 - z1);
        const mx = (x1 + x2) * 0.5, my = (y1 + y2) * 0.5, mz = (z1 + z2) * 0.5;
        const slope = Math.atan2(y2 - y1, len);
        const rail = new THREE.Mesh(new THREE.BoxGeometry(0.24, 0.2, len), railMat);
        rail.position.set(mx, my + 1.05, mz);
        rail.rotation.order = 'YXZ';
        rail.rotation.y = ang;
        rail.rotation.x = -slope;
        g.add(rail);
        const bars = Math.max(3, Math.floor(len / 1.1));
        for (let i = 0; i <= bars; i++) {
            const u = i / bars;
            const bar = new THREE.Mesh(new THREE.CylinderGeometry(0.05, 0.05, 1.0, 6), railMat);
            bar.position.set(x1 + (x2 - x1) * u, y1 + (y2 - y1) * u + 0.52, z1 + (z2 - z1) * u);
            g.add(bar);
        }
    }

    // Build along local +Z (from z = -9 lower plaza to z = +11 upper Strudlhofgasse)
    // 1. Lower stone retaining wall + semicircular Jugendstil wall fountain (Brunnen)
    const lowerWall = new THREE.Mesh(new THREE.BoxGeometry(16, 4.6, 4.2), stone);
    lowerWall.position.set(0, 2.3, -1.5);
    lowerWall.castShadow = true;
    lowerWall.receiveShadow = true;
    g.add(lowerWall);

    const fountainNiche = new THREE.Mesh(new THREE.CylinderGeometry(2.6, 2.8, 3.8, 16, 1, false, Math.PI, Math.PI), stoneDark);
    fountainNiche.position.set(0, 2.0, -3.5);
    const basin = new THREE.Mesh(new THREE.CylinderGeometry(2.8, 2.4, 1.1, 18), stoneDark);
    basin.position.set(0, 0.55, -4.4);
    const water = new THREE.Mesh(new THREE.CylinderGeometry(2.45, 2.45, 0.2, 18), waterMat);
    water.position.set(0, 1.05, -4.4);
    const spout = new THREE.Mesh(new THREE.SphereGeometry(0.38, 10, 8), bronzeMat);
    spout.position.set(0, 2.5, -3.7);
    g.add(fountainNiche, basin, water, spout);

    // 2. Twin lower curved/angled flights wrapping up around the fountain to the middle terrace (y=0 -> y=4.6)
    for (const side of [-1, 1]) {
        for (let i = 0; i < 10; i++) {
            const u = i / 9;
            const step = new THREE.Mesh(new THREE.BoxGeometry(3.8, 0.48, 0.95), stone);
            step.position.set(side * (5.2 + Math.sin(u * Math.PI) * 1.4), 0.24 + u * 4.3, -7.8 + u * 6.8);
            step.receiveShadow = true;
            g.add(step);
        }
        addBalustrade(side * 7.2, 0.2, -7.8, side * 7.6, 4.6, -1.0);
        addCandelabra(side * 7.3, 0, -8.2);
    }

    // 3. Grand middle semicircular terrace (y = 4.6) with green wrought-iron balustrades & lamps
    const midTerrace = new THREE.Mesh(new THREE.BoxGeometry(16.5, 4.6, 5.2), stone);
    midTerrace.position.set(0, 2.3, 1.5);
    midTerrace.receiveShadow = true;
    g.add(midTerrace);
    addBalustrade(-7.8, 4.6, -1.0, 7.8, 4.6, -1.0);
    addCandelabra(-7.6, 4.6, -0.8);
    addCandelabra(7.6, 4.6, -0.8);

    // 4. Upper retaining wall + twin upper flights rising to top Strudlhofgasse parapet (y=4.6 -> y=9.2)
    const upperWall = new THREE.Mesh(new THREE.BoxGeometry(18, 9.2, 4.4), stone);
    upperWall.position.set(0, 4.6, 9.4);
    upperWall.castShadow = true;
    upperWall.receiveShadow = true;
    g.add(upperWall);

    for (const side of [-1, 1]) {
        for (let i = 0; i < 10; i++) {
            const u = i / 9;
            const step = new THREE.Mesh(new THREE.BoxGeometry(4.2, 0.48, 0.9), stone);
            step.position.set(side * 5.6, 4.84 + u * 4.3, 3.4 + u * 5.8);
            step.receiveShadow = true;
            g.add(step);
        }
        addBalustrade(side * 7.8, 4.6, 3.2, side * 7.8, 9.2, 9.2);
        addCandelabra(side * 8.2, 9.2, 9.4);
    }

    // Top Strudlhofgasse balustrade parapet
    addBalustrade(-8.2, 9.2, 7.4, 8.2, 9.2, 7.4);

    // Align strictly along OSM stair bearing (lower east -> upper west Strudlhofgasse)
    g.rotation.y = meta.ang;
    return g;
}
