// GameCraft world client: an Overte entity script.
//
// It sits on one invisible root entity in the domain. Every visitor's client runs it,
// connects to the GameCraft host, builds the moving parts from local entities (only that
// visitor sees and owns them, so nobody needs edit rights) and blends them from one state to
// the next. The shaft and the landings are real entities, because avatars collide only with
// those. Clicks go back to the host, which alone knows the rules.
//
// The host serves this file at /world.js and puts its own address into HOST.
(function () {
    var HOST = "GAMECRAFT_HOST";
    var ME = "gamecraft-world";

    var root = null;            // position of the root entity
    var rootID = null;
    var socket = null;
    var stopped = false;
    var retryMs = 1000;
    var scene = null;
    var ids = [];               // entity per scene item
    var extras = [];            // lights, labels, zone
    var buttons = {};           // entity id -> button name
    var ours = {};              // entity id -> true
    var panel = null;
    var apprentice = null;
    var tween = null;           // { from, to, start, ms }
    var sounds = {};
    var injectors = [];

    function log(text) { print("[" + ME + "] " + text); }
    function vec(a) { return { x: a[0], y: a[1], z: a[2] }; }
    function world(a) { return Vec3.sum(root, vec(a)); }
    function quat(p) { return { x: p[3], y: p[4], z: p[5], w: p[6] }; }

    function add(props) {
        props.grab = { grabbable: false };
        props.lifetime = -1;
        var id = Entities.addEntity(props, "local");
        ours[id] = true;
        return id;
    }

    function place(item, position, rotation) {
        // a model entity is centred on its bounding box, a pose is about the model's origin
        var centre = Vec3.multiplyQbyV(rotation, vec(scene.models[item.model].centre));
        return { position: Vec3.sum(position, centre), rotation: rotation };
    }

    function clear() {
        var i;
        for (i = 0; i < ids.length; i++) { if (ids[i]) { Entities.deleteEntity(ids[i]); } }
        for (i = 0; i < extras.length; i++) { Entities.deleteEntity(extras[i]); }
        ids = [];
        extras = [];
        buttons = {};
        ours = {};
        panel = null;
        tween = null;
    }

    function text(label, lines, name) {
        return add({
            type: "Text", name: name,
            position: world(label.at),
            // the balcony is on the west side, so signs face west
            rotation: Quat.fromPitchYawRollDegrees(0, -90, 0),
            dimensions: { x: label.size[0], y: label.size[1], z: 0.01 },
            text: lines, lineHeight: label.line, alignment: "center",
            textColor: { red: 255, green: 226, blue: 170 }, textAlpha: 1,
            backgroundColor: { red: 24, green: 18, blue: 16 }, backgroundAlpha: 0.85,
            topMargin: 0.03, unlit: true, canCastShadow: false, collisionless: true
        });
    }

    function build(message) {
        clear();
        scene = message;
        var i;
        for (i = 0; i < scene.items.length; i++) {
            var item = scene.items[i];
            // what is solid is a real entity of the world, not one of ours
            if (item.placed) { ids.push(null); continue; }
            var model = scene.models[item.model];
            var where = place(item, world(item.pose), quat(item.pose));
            var props = {
                type: "Model", name: ME + " " + item.model,
                modelURL: "http://" + HOST + "/model/" + model.file,
                position: where.position, rotation: where.rotation,
                dimensions: vec(model.size),
                shapeType: item.solid, collisionless: item.solid === "none"
            };
            if (item.spin) {
                props.angularVelocity = vec(item.spin);
                props.angularDamping = 0;
                props.shapeType = "box";
                props.collisionless = true;
            }
            var id = add(props);
            ids.push(id);
            if (item.button) { buttons[id] = item.button; }
            if (item.model === "apprentice") { apprentice = id; }
        }
        for (i = 0; i < scene.lights.length; i++) {
            var r = scene.lights[i].radius * 2;
            extras.push(add({
                type: "Light", name: ME + " lamp", position: world(scene.lights[i].at),
                dimensions: { x: r, y: r, z: r }, color: { red: 255, green: 186, blue: 108 },
                intensity: 6, falloffRadius: 1.2, isSpotlight: false, collisionless: true
            }));
        }
        for (i = 0; i < scene.labels.length; i++) {
            extras.push(text(scene.labels[i], scene.labels[i].text, ME + " label"));
        }
        panel = text(scene.panel, "", ME + " panel");
        extras.push(panel);
        extras.push(add({
            type: "Zone", name: ME + " night", position: root,
            dimensions: { x: 300, y: 300, z: 300 }, collisionless: true, shapeType: "box",
            skyboxMode: "enabled", backgroundMode: "skybox",
            skybox: { url: "http://" + HOST + "/sky.png", color: { red: 255, green: 255, blue: 255 } },
            ambientLightMode: "enabled",
            ambientLight: { ambientURL: "http://" + HOST + "/sky.png", ambientIntensity: 3 },
            keyLightMode: "enabled",
            keyLight: { color: { red: 150, green: 172, blue: 255 }, intensity: 1.8,
                        direction: { x: 0.35, y: -0.9, z: -0.25 }, castShadows: true },
            hazeMode: "disabled", bloomMode: "enabled",
            bloom: { bloomIntensity: 0.35, bloomThreshold: 0.75, bloomSize: 0.7 }
        }));
        log("scene built, " + ids.length + " items");
    }

    function pose(i, from, to, t) {
        var a = from[i];
        var b = to[i];
        if (!a || !b || !ids[i]) { return; }
        var p = { x: a[0] + (b[0] - a[0]) * t, y: a[1] + (b[1] - a[1]) * t, z: a[2] + (b[2] - a[2]) * t };
        var q = Quat.slerp(quat(a), quat(b), t);
        Entities.editEntity(ids[i], place(scene.items[i], Vec3.sum(root, p), q));
    }

    function draw(t) {
        for (var i = 0; i < ids.length; i++) {
            if (tween.first || !tween.same[i]) { pose(i, tween.from, tween.to, t); }
        }
    }

    function state(message) {
        if (!scene) { return; }
        var same = [];
        for (var i = 0; i < message.to.length; i++) {
            same.push(JSON.stringify(message.from[i]) === JSON.stringify(message.to[i]));
        }
        tween = { from: message.from, to: message.to, same: same, first: true, start: Date.now(), ms: message.ms };
        Entities.editEntity(panel, { text: message.panel });
        for (var k = 0; k < message.sounds.length; k++) { play(message.sounds[k], message.sound_at); }
    }

    function play(name, at) {
        var sound = sounds[name];
        if (!sound || !sound.downloaded) { return; }
        injectors.push(Audio.playSound(sound, { position: world(at), volume: name === "tick" || name === "tock" ? 0.25 : 0.6, localOnly: true }));
        while (injectors.length > 8) { injectors.shift(); }
    }

    function frame() {
        if (tween) {
            var t = Math.min(1, (Date.now() - tween.start) / Math.max(1, tween.ms));
            draw(t * t * (3 - 2 * t));
            tween.first = false;
            if (t >= 1) { tween = null; }
        }
        // whoever falls into the shaft is put back on the balcony
        if (scene) {
            var d = Vec3.subtract(MyAvatar.position, root);
            if (d.y < scene.falls_below && d.y > -60 && Math.sqrt(d.x * d.x + d.z * d.z) < scene.radius) {
                MyAvatar.goToLocation(world(scene.arrival), true, Quat.fromPitchYawRollDegrees(0, -90, 0), false);
            }
        }
    }

    function send(message) {
        if (socket && socket.readyState === 1) { socket.send(JSON.stringify(message)); }
    }

    function isOurs(id) {
        return ours[id] || id === rootID ||
            String(Entities.getEntityProperties(id, ["name"]).name).indexOf(ME + " ") === 0;
    }

    function pressed(id, event) {
        if (!scene || !isOurs(id) || (event.isPrimaryButton === false && event.button !== "Primary")) { return; }
        if (buttons[id]) {
            send({ type: "button", name: buttons[id] });
            return;
        }
        if (id === apprentice) {
            send({ type: "button", name: "wait" });
            return;
        }
        // The cell pointed at: whatever the ray met first (a lamp, a rail, the pendulum), follow
        // it on to the height of the landings. Pointer events have a direction but no origin.
        if (!event.pos3D) { return; }
        var hit = Vec3.subtract(event.pos3D, root);
        var way = event.direction;
        if (Math.abs(hit.y) > 0.05 && way && Math.abs(way.y) > 0.001) {
            hit = Vec3.sum(hit, Vec3.multiply(-hit.y / way.y, way));
        }
        var x = Math.round(hit.x / scene.cell + (scene.grid[0] - 1) / 2);
        var y = Math.round(hit.z / scene.cell + (scene.grid[1] - 1) / 2);
        if (x >= 0 && y >= 0 && x < scene.grid[0] && y < scene.grid[1]) { send({ type: "cell", x: x, y: y }); }
    }

    function connect() {
        if (stopped) { return; }
        socket = new WebSocket("ws://" + HOST + "/play");
        socket.onopen = function () { retryMs = 1000; log("connected to " + HOST); };
        socket.onmessage = function (event) {
            try {
                var message = JSON.parse(event.data);
                if (message.type === "scene") { build(message); }
                if (message.type === "state") { state(message); }
            } catch (e) { log("message failed: " + e); }
        };
        socket.onclose = function () {
            if (stopped) { return; }
            Script.setTimeout(connect, retryMs);
            retryMs = Math.min(retryMs * 2, 15000);
        };
        socket.onerror = function () { log("no GameCraft host at " + HOST); };
    }

    this.preload = function (entityID) {
        rootID = entityID;
        root = Entities.getEntityProperties(entityID, ["position"]).position;
        var names = ["tick", "tock", "unwind", "tower_bell", "win_chime"];
        for (var i = 0; i < names.length; i++) {
            sounds[names[i]] = SoundCache.getSound("http://" + HOST + "/sound/" + names[i] + ".wav");
        }
        Entities.mousePressOnEntity.connect(pressed);
        Script.update.connect(frame);
        connect();
    };

    this.unload = function () {
        stopped = true;
        Entities.mousePressOnEntity.disconnect(pressed);
        Script.update.disconnect(frame);
        if (socket) { socket.close(); }
        clear();
    };
})
