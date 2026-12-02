# `gamecraft-gltf` (L1 Deterministic glTF 2.0 Exporter)

Deterministic glTF 2.0 exporter for GameCraft / Godot scenes plus shared primitive tessellation (boxes, spheres, cylinders, meshes, base64 buffer encoding, and PBR color materials).

## Unity / Unreal bridge (Wavefront OBJ + MTL)

`to_obj` / `obj_from_tscn` / `obj_from_tscn_file` emit the same tessellated
triangles baked into world space, with sRGB MTL materials. Both engines import
OBJ natively, so this is the zero-dependency hand-off: no editor, no licence,
no headless pass. CLI: `gamecraft-cli gltf --out tower.obj` writes `tower.obj`
plus sibling `tower.mtl`. Collision leaves are skipped; textured materials keep
their triplanar UVs, everything else exports untextured but correctly posed.

