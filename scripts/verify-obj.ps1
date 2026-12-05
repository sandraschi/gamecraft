# OBJ gate verifier.
#
# Checks every `.obj` in a folder (as written by
# `gamecraft-cli gltf --obj-out <dir>`): the `mtllib` sibling exists and names
# materials, every face index lands inside the declared `v`/`vt`/`vn` counts,
# and each file actually contains objects and faces. No renderer, no engine.
#
# Exits 1 if any file fails. Usage: `pwsh -NoProfile -File scripts/verify-obj.ps1 target/obj`

param(
    [Parameter(Mandatory = $true)]
    [string]$Dir,
    # Slugs whose scenes are intentionally mesh-free: all geometry is spawned
    # at runtime by GDScript (e.g. sokoban builds its BoxMesh grid in
    # scripts/sokoban_pack.gd). Empty export passes with a SKIP line.
    [string[]]$AllowEmpty = @()
)

$fail = 0
$files = Get-ChildItem -Path $Dir -Filter '*.obj'
if ($files.Count -eq 0) {
    Write-Host ("no .obj files in {0}" -f $Dir)
    exit 1
}

foreach ($file in $files) {
    $slug = [System.IO.Path]::GetFileNameWithoutExtension($file.Name)
    $problems = @()
    $verts = 0
    $uvs = 0
    $normals = 0
    $objects = 0
    $faces = 0
    $mtllib = ''
    foreach ($line in [System.IO.File]::ReadAllLines($file.FullName)) {
        if ($line.StartsWith('v ')) { $verts++ }
        elseif ($line.StartsWith('vt ')) { $uvs++ }
        elseif ($line.StartsWith('vn ')) { $normals++ }
        elseif ($line.StartsWith('o ')) { $objects++ }
        elseif ($line.StartsWith('mtllib ')) { $mtllib = $line.Substring(7).Trim() }
        elseif ($line.StartsWith('f ')) {
            $faces++
            foreach ($token in $line.Substring(2).Trim().Split(' ')) {
                $parts = $token.Split('/')
                $vi = [int]$parts[0]
                if ($vi -lt 1 -or $vi -gt $verts) {
                    $problems += ("face {0}: v index {1} out of {2}" -f $faces, $vi, $verts)
                }
                if ($parts.Count -gt 1 -and $parts[1] -ne '') {
                    $ti = [int]$parts[1]
                    if ($ti -lt 1 -or $ti -gt $uvs) {
                        $problems += ("face {0}: vt index {1} out of {2}" -f $faces, $ti, $uvs)
                    }
                }
                if ($parts.Count -gt 2 -and $parts[2] -ne '') {
                    $ni = [int]$parts[2]
                    if ($ni -lt 1 -or $ni -gt $normals) {
                        $problems += ("face {0}: vn index {1} out of {2}" -f $faces, $ni, $normals)
                    }
                }
            }
        }
    }
    if ($objects -eq 0 -and $faces -eq 0 -and $AllowEmpty -contains $slug) {
        Write-Host ("{0}: SKIP (runtime-spawned geometry, static scene mesh-free)" -f $slug)
        continue
    }
    if ($objects -eq 0) { $problems += 'no o objects' }
    if ($faces -eq 0) { $problems += 'no f faces' }
    if ($mtllib -eq '') {
        $problems += 'no mtllib line'
    }
    else {
        $mtlPath = Join-Path -Path $Dir -ChildPath $mtllib
        if (-not (Test-Path -Path $mtlPath)) {
            $problems += ("missing sibling {0}" -f $mtllib)
        }
        elseif ((Get-Item -Path $mtlPath).Length -eq 0) {
            $problems += ("empty sibling {0}" -f $mtllib)
        }
        elseif (@(Select-String -Path $mtlPath -Pattern '^newmtl ').Count -eq 0) {
            $problems += ("no newmtl in {0}" -f $mtllib)
        }
    }
    if ($problems.Count -gt 0) {
        $fail++
        Write-Host ("{0}: FAIL {1}" -f $slug, ($problems -join '; '))
    }
    else {
        Write-Host ("{0}: {1} objects, {2} faces, {3}v/{4}vt/{5}vn OK" -f $slug, $objects, $faces, $verts, $uvs, $normals)
    }
}

if ($fail -gt 0) {
    Write-Host ("{0} file(s) failed" -f $fail)
    exit 1
}
Write-Host ("{0} files verified" -f $files.Count)
