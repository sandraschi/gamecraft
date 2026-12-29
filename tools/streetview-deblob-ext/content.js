// Street View Mannequin De-Blob Prototype
// Detects low-variance skin-tone Gaussian blur blobs on Google Street View's canvas
// and overlays smooth, lighting-matched architectural mannequin ovals.

(() => {
    if (window.__svDeblobLoaded) return;
    window.__svDeblobLoaded = true;

    let overlay = null;
    let active = false;

    function createUI() {
        const btn = document.createElement('button');
        btn.id = 'sv-deblob-btn';
        btn.textContent = 'De-Blob Faces: OFF';
        Object.assign(btn.style, {
            position: 'fixed',
            bottom: '28px',
            left: '50%',
            transform: 'translateX(-50%)',
            zIndex: '999999',
            padding: '8px 14px',
            borderRadius: '999px',
            border: '1px solid rgba(240,190,89,0.7)',
            background: 'rgba(22, 20, 18, 0.88)',
            color: '#f7efe2',
            fontFamily: '"Segoe UI", system-ui, sans-serif',
            fontSize: '13px',
            fontWeight: '600',
            cursor: 'pointer',
            boxShadow: '0 6px 20px rgba(0,0,0,0.35)',
        });
        btn.addEventListener('click', () => {
            active = !active;
            btn.textContent = active ? 'De-Blob Faces: ON (Click to clear)' : 'De-Blob Faces: OFF';
            btn.style.background = active ? '#f0be59' : 'rgba(22, 20, 18, 0.88)';
            btn.style.color = active ? '#1a1714' : '#f7efe2';
            if (active) runDeBlob();
            else clearOverlay();
        });
        document.body.appendChild(btn);
    }

    function clearOverlay() {
        if (overlay) {
            overlay.remove();
            overlay = null;
        }
    }

    function findStreetViewCanvas() {
        const canvases = [...document.querySelectorAll('canvas')];
        canvases.sort((a, b) => b.width * b.height - a.width * a.height);
        return canvases[0] || null;
    }

    // Simple skin-chroma + low-local-variance detector (finds smeared Gaussian face blurs)
    function isSkinChroma(r, g, b) {
        return r > 95 && g > 50 && b > 30 && r > g && r > b && (r - Math.min(g, b)) > 15 && Math.abs(r - g) > 10;
    }

    function runDeBlob() {
        clearOverlay();
        const src = findStreetViewCanvas();
        if (!src) return;
        const rect = src.getBoundingClientRect();

        // Downsample to 320px wide for fast <15ms blob detection
        const scale = 320 / Math.max(1, rect.width);
        const sw = Math.max(1, Math.round(rect.width * scale));
        const sh = Math.max(1, Math.round(rect.height * scale));
        const work = document.createElement('canvas');
        work.width = sw;
        work.height = sh;
        const wctx = work.getContext('2d', { willReadFrequently: true });
        try {
            wctx.drawImage(src, 0, 0, sw, sh);
        } catch {
            return;
        }
        const img = wctx.getImageData(0, 0, sw, sh);
        const d = img.data;

        // Mark pixels that are both skin-toned AND locally ultra-smooth (blur signature)
        const mask = new Uint8Array(sw * sh);
        for (let y = 2; y < sh - 2; y++) {
            for (let x = 2; x < sw - 2; x++) {
                const idx = (y * sw + x) * 4;
                const r = d[idx], g = d[idx + 1], b = d[idx + 2];
                if (!isSkinChroma(r, g, b)) continue;
                const idxR = idx + 4;
                const idxD = idx + sw * 4;
                const grad = Math.abs(r - d[idxR]) + Math.abs(g - d[idxR + 1]) + Math.abs(r - d[idxD]) + Math.abs(g - d[idxD + 1]);
                if (grad < 22) mask[y * sw + x] = 1;
            }
        }

        // Connected-components clustering for head-sized ovals
        const visited = new Uint8Array(sw * sh);
        const blobs = [];
        for (let y = 2; y < sh - 2; y++) {
            for (let x = 2; x < sw - 2; x++) {
                const start = y * sw + x;
                if (!mask[start] || visited[start]) continue;
                const q = [start];
                visited[start] = 1;
                let minX = x, maxX = x, minY = y, maxY = y;
                let sumR = 0, sumG = 0, sumB = 0, count = 0;
                while (q.length) {
                    const p = q.pop();
                    const px = p % sw;
                    const py = (p / sw) | 0;
                    const di = p * 4;
                    sumR += d[di]; sumG += d[di + 1]; sumB += d[di + 2];
                    count++;
                    if (px < minX) minX = px;
                    if (px > maxX) maxX = px;
                    if (py < minY) minY = py;
                    if (py > maxY) maxY = py;
                    for (const np of [p - 1, p + 1, p - sw, p + sw]) {
                        if (np >= 0 && np < sw * sh && mask[np] && !visited[np]) {
                            visited[np] = 1;
                            q.push(np);
                        }
                    }
                }
                const bw = maxX - minX + 1;
                const bh = maxY - minY + 1;
                const aspect = bh / Math.max(1, bw);
                // Head-shaped oval heuristic: reasonable size & vertical aspect ratio
                if (count >= 18 && count <= 1400 && aspect >= 0.75 && aspect <= 2.1) {
                    blobs.push({
                        cx: ((minX + maxX) * 0.5) / scale,
                        cy: ((minY + maxY) * 0.5) / scale,
                        rx: (bw * 0.54) / scale,
                        ry: (bh * 0.56) / scale,
                        r: Math.round(sumR / count),
                        g: Math.round(sumG / count),
                        b: Math.round(sumB / count),
                    });
                }
            }
        }

        // Draw crisp, lighting-matched smooth architectural mannequin ovals over each detected blur blob
        overlay = document.createElement('canvas');
        overlay.width = Math.round(rect.width);
        overlay.height = Math.round(rect.height);
        Object.assign(overlay.style, {
            position: 'fixed',
            left: `${rect.left}px`,
            top: `${rect.top}px`,
            width: `${rect.width}px`,
            height: `${rect.height}px`,
            pointerEvents: 'none',
            zIndex: '999990',
        });
        const octx = overlay.getContext('2d');
        for (const bl of blobs) {
            const hi = `rgb(${Math.min(255, bl.r + 32)}, ${Math.min(255, bl.g + 26)}, ${Math.min(255, bl.b + 22)})`;
            const mid = `rgb(${bl.r}, ${bl.g}, ${bl.b})`;
            const shd = `rgb(${Math.max(0, bl.r - 45)}, ${Math.max(0, bl.g - 42)}, ${Math.max(0, bl.b - 38)})`;

            const grad = octx.createRadialGradient(
                bl.cx - bl.rx * 0.25,
                bl.cy - bl.ry * 0.25,
                bl.rx * 0.1,
                bl.cx,
                bl.cy,
                Math.max(bl.rx, bl.ry) * 1.05
            );
            grad.addColorStop(0, hi);
            grad.addColorStop(0.62, mid);
            grad.addColorStop(1, shd);

            octx.save();
            octx.beginPath();
            octx.ellipse(bl.cx, bl.cy, bl.rx, bl.ry, 0, 0, Math.PI * 2);
            octx.fillStyle = grad;
            octx.fill();
            octx.lineWidth = 1.2;
            octx.strokeStyle = 'rgba(40, 30, 24, 0.25)';
            octx.stroke();
            octx.restore();
        }
        document.body.appendChild(overlay);
    }

    createUI();
})();
