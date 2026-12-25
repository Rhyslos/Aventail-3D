# Opens each scene Godot imported from the models folder and checks it:
# every file holds at least one mesh, and the file with Godot's collision
# names (godot-collision.glb) gets its collision shapes, as does the file
# with collision in parts (godot-collision-parts.glb), and the levels of
# detail (godot-lods.glb, imported with lod_ranges.gd) are shown between
# their distances and have their real shapes (decision 0165). In every
# file, the way Godot finds "up the picture" on a surface (from its normal
# and tangent) must be up the picture, or a normal map's bumps are lit
# upside down (decision 0322; godot-bump.glb holds one to look at). Run by
# godot-import.sh after the import; prints "FAILED" lines for problems.
extends SceneTree


func _init() -> void:
	var failed := false
	var dir := DirAccess.open("res://models")
	if dir == null:
		print("FAILED: no models folder")
		quit(1)
		return
	for name in dir.get_files():
		if not name.ends_with(".glb"):
			continue
		var packed: PackedScene = load("res://models/" + name)
		if packed == null:
			print("FAILED: %s didn't load" % name)
			failed = true
			continue
		var root := packed.instantiate()
		var meshes := count(root, "MeshInstance3D")
		var shapes := count(root, "CollisionShape3D")
		print("%s: %d meshes, %d collision shapes" % [name, meshes, shapes])
		if meshes == 0:
			print("FAILED: %s has no meshes" % name)
			failed = true
		# Cube-col, Sphere-convcol and the cylinder's box each become one.
		if name == "godot-collision.glb" and shapes < 3:
			print("FAILED: %s should have 3 collision shapes" % name)
			failed = true
		# The arch's and the ring's parts (decision 0151) each become one,
		# and aren't drawn: only the two shapes are meshes.
		if name == "godot-collision-parts.glb" and (shapes < 5 or meshes != 2):
			print("FAILED: %s should have 2 meshes and 5 or more collision shapes" % name)
			failed = true
		if name == "godot-lods.glb" and not (lods_ranged(root) and lods_shaped(root)):
			failed = true
		if not green_is_up(root, name):
			failed = true
		if name == "vertex-colours.glb" and not colours_shown(root):
			failed = true
		root.free()
	if not failed:
		print("All scenes checked")
	quit(1 if failed else 0)


# Whether the sphere and the ring of godot-lods.glb came in with three
# levels each, shown one after another from 10 m, 20 m and 40 m (the
# standard distances), by the post-import script.
func lods_ranged(root: Node) -> bool:
	var ok := true
	for shape in ["Sphere", "Torus"]:
		var begins := [0.0, 10.0, 20.0, 40.0]
		var ends := [10.0, 20.0, 40.0, 0.0]
		for level in 4:
			var node_name: String = shape if level == 0 else "%s_LOD%d" % [shape, level]
			var node := root.find_child(node_name, true, false) as GeometryInstance3D
			if node == null:
				print("FAILED: godot-lods.glb has no %s" % node_name)
				ok = false
				continue
			if not node.visible or not is_equal_approx(node.visibility_range_begin, begins[level]) \
					or not is_equal_approx(node.visibility_range_end, ends[level]):
				print("FAILED: %s is shown from %s to %s (visible %s)" % [node_name,
						node.visibility_range_begin, node.visibility_range_end, node.visible])
				ok = false
	return ok


# Whether godot-lods.glb's levels are their real shapes (decision 0165):
# the sphere's first level, without its Subdivide, has far fewer triangles
# than the smoothed sphere, its second (smoothed once) fewer than it, and
# the ring's hand-made second level came in as that level only, never as
# a mesh of its own ("Torus LOD2"), with the slice taken out of it.
func lods_shaped(root: Node) -> bool:
	var ok := true
	var sphere := triangles(root, "Sphere")
	var first := triangles(root, "Sphere_LOD1")
	var second := triangles(root, "Sphere_LOD2")
	if not (first * 4 <= sphere and second < sphere):
		print("FAILED: the sphere's levels have %d and %d triangles, the sphere %d" % [first,
				second, sphere])
		ok = false
	if root.find_child("Torus LOD2", true, false) != null \
			or root.find_child("Torus_LOD2", true, false) == null:
		print("FAILED: the ring's hand-made level should come in as Torus_LOD2 only")
		ok = false
	if triangles(root, "Torus_LOD2") >= triangles(root, "Torus"):
		print("FAILED: the ring's hand-made level should have a slice taken out")
		ok = false
	print("godot-lods.glb: Sphere %d, LOD1 %d, LOD2 %d triangles; Torus %d, LOD2 %d" % [sphere,
			first, second, triangles(root, "Torus"), triangles(root, "Torus_LOD2")])
	return ok


# The triangles of the mesh of node `name` under `root` (0 without one).
func triangles(root: Node, name: String) -> int:
	var node := root.find_child(name, true, false) as MeshInstance3D
	if node == null or node.mesh == null:
		return 0
	return node.mesh.get_faces().size() / 3


# How many nodes of `kind` are in the tree under `node`, itself included.
func count(node: Node, kind: String) -> int:
	var n := 1 if node.is_class(kind) else 0
	for child in node.get_children():
		n += count(child, kind)
	return n


# Whether vertex-colours.glb's cubes are green and red (decision 0323):
# Godot multiplies the vertex colours with the material's, so the green
# one's material must be white. (Godot 4.7 to 4.7.2 forget to turn the
# vertex colours on for a mesh of one material, a fault mended after them,
# so whether they are on isn't checked, only what they give.)
func colours_shown(root: Node) -> bool:
	var seen := {}
	for instance: MeshInstance3D in root.find_children("*", "MeshInstance3D", true, false):
		var material: BaseMaterial3D = instance.mesh.surface_get_material(0)
		var colour: Color = material.albedo_color
		var own = instance.mesh.surface_get_arrays(0)[Mesh.ARRAY_COLOR]
		if own != null:
			colour *= own[0]
		seen[colour.to_html(false)] = true
	if seen.has("00ff00") and seen.has("ff0000") and seen.size() == 2:
		return true
	print("FAILED: vertex-colours.glb's cubes are %s, not green and red" % [seen.keys()])
	return false


# Whether green points up the picture on every triangle under `node`, as
# Godot's own shader reads it: cross(normal, tangent) * w against the way
# the texture's V runs over the triangle.
func green_is_up(node: Node, file: String) -> bool:
	var ok := true
	var instance := node as MeshInstance3D
	if instance != null and instance.mesh is ArrayMesh:
		var mesh := instance.mesh as ArrayMesh
		for surface in mesh.get_surface_count():
			if mesh.surface_get_format(surface) & Mesh.ARRAY_FORMAT_TANGENT:
				var wrong := upside_down(mesh.surface_get_arrays(surface))
				if wrong > 0:
					print("FAILED: %s: %d triangles of %s read a normal map upside down" % [file,
							wrong, node.name])
					ok = false
	for child in node.get_children():
		ok = green_is_up(child, file) and ok
	return ok


# How many triangles of a surface read a normal map's green as down.
func upside_down(arrays: Array) -> int:
	var points: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
	var normals: PackedVector3Array = arrays[Mesh.ARRAY_NORMAL]
	var tangents: PackedFloat32Array = arrays[Mesh.ARRAY_TANGENT]
	var uvs = arrays[Mesh.ARRAY_TEX_UV]
	var index: PackedInt32Array = arrays[Mesh.ARRAY_INDEX]
	if uvs == null:
		return 0
	var wrong := 0
	for t in index.size() / 3:
		var c := [index[t * 3], index[t * 3 + 1], index[t * 3 + 2]]
		var e1: Vector3 = points[c[1]] - points[c[0]]
		var e2: Vector3 = points[c[2]] - points[c[0]]
		var d1: Vector2 = uvs[c[1]] - uvs[c[0]]
		var d2: Vector2 = uvs[c[2]] - uvs[c[0]]
		var area := d1.cross(d2)
		if absf(area) < 1e-6 or e1.cross(e2).length() < 1e-7:
			continue
		# The way V falls: V counts down the picture, so up is against it.
		var up := -(e2 * d1.x - e1 * d2.x) / area
		var read := Vector3.ZERO
		for v in c:
			var tangent := Vector3(tangents[v * 4], tangents[v * 4 + 1], tangents[v * 4 + 2])
			read += normals[v].cross(tangent) * tangents[v * 4 + 3]
		if read.dot(up) <= 0.0:
			wrong += 1
	return wrong
