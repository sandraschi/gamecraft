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
