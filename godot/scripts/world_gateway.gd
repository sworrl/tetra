extends Node
## Read-only HTTP gateway client for the Rust-authored world:
##   GET <http-base>/api/godot/bootstrap
##   GET <http-base>/api/godot/chunks/{face}/{cx}/{cy}
## Uses a small pool of HTTPRequest nodes and returns parsed JSON dictionaries.

# The first cold /api/godot/bootstrap on the 2-core production container builds
# four hydrology atlases sequentially (~19 s). Keep a generous bootstrap timeout
# so a cold live shard still opens; warm chunks normally arrive in milliseconds.
const REQUEST_TIMEOUT_SEC := 45.0
const CHUNK_CONCURRENCY := 6

var requests_made: int = 0
var requests_failed: int = 0


func fetch_bootstrap(http_base: String) -> Dictionary:
	var url := _join_url(http_base, "/api/godot/bootstrap")
	return await get_json(url)


func fetch_chunks(http_base: String, face: String, coords: Array, on_chunk: Callable, concurrency: int = CHUNK_CONCURRENCY) -> Dictionary:
	## Fetches every chunk in `coords` (Array of Vector2i) with bounded concurrency.
	## `on_chunk.call(coord: Vector2i, payload: Dictionary)` is invoked as each arrives.
	## Returns {"ok": int, "failed": int, "errors": Array[String]}.
	var queue: Array = []
	for c in coords:
		queue.append(c)
	var result := {"ok": 0, "failed": 0, "errors": []}
	if queue.is_empty():
		return result
	var workers := mini(maxi(concurrency, 1), queue.size())
	var shared := {"remaining": workers, "result": result}
	for i in range(workers):
		_chunk_worker(http_base, face, queue, shared, on_chunk)
	while shared.remaining > 0:
		await get_tree().process_frame
	return result


func _chunk_worker(http_base: String, face: String, queue: Array, shared: Dictionary, on_chunk: Callable) -> void:
	var result: Dictionary = shared.result
	while not queue.is_empty():
		var coord: Vector2i = queue.pop_front()
		var url := _join_url(http_base, "/api/godot/chunks/%s/%d/%d" % [face, coord.x, coord.y])
		var r: Dictionary = await get_json(url)
		if r.ok:
			result.ok += 1
			on_chunk.call(coord, r.data)
		else:
			result.failed += 1
			if result.errors.size() < 8:
				result.errors.append(str(r.error))
	shared.remaining -= 1


func get_json(url: String) -> Dictionary:
	var req := HTTPRequest.new()
	req.timeout = REQUEST_TIMEOUT_SEC
	req.use_threads = true
	req.accept_gzip = true
	add_child(req)
	requests_made += 1
	var err := req.request(url, PackedStringArray(["Accept: application/json"]))
	if err != OK:
		requests_failed += 1
		req.queue_free()
		return {"ok": false, "code": 0, "data": {}, "error": "HTTPRequest.request failed (%d) for %s" % [err, url]}
	var response: Array = await req.request_completed
	req.queue_free()
	var result_code := int(response[0])
	var status_code := int(response[1])
	var body: PackedByteArray = response[3]
	if result_code != HTTPRequest.RESULT_SUCCESS:
		requests_failed += 1
		return {"ok": false, "code": status_code, "data": {}, "error": "Request failed (result %d) for %s" % [result_code, url]}
	var text := body.get_string_from_utf8()
	var parsed: Variant = JSON.parse_string(text)
	if typeof(parsed) != TYPE_DICTIONARY:
		requests_failed += 1
		return {"ok": false, "code": status_code, "data": {}, "error": "Non-JSON response (HTTP %d) from %s" % [status_code, url]}
	var data: Dictionary = parsed
	if status_code < 200 or status_code >= 300:
		requests_failed += 1
		return {"ok": false, "code": status_code, "data": data, "error": "HTTP %d from %s: %s" % [status_code, url, str(data.get("error", text.substr(0, 140)))]}
	return {"ok": true, "code": status_code, "data": data, "error": ""}


func _join_url(base: String, path: String) -> String:
	var b := base.strip_edges()
	while b.ends_with("/"):
		b = b.substr(0, b.length() - 1)
	return b + path
