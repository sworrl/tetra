extends Node
## WebSocket transport for the Tetra legacy JSON protocol (ws://<host>:<port>/ws).
##
## The server uses serde's externally-tagged enum encoding:
##   client -> {"Join": {...}}, {"Move": {"pos": {...}, "yaw": 0.0}}
##   server -> {"Welcome": {...}}, {"WorldTick": {...}}, {"SystemLog": {"message": "..."}}, ...
## Unknown/newer server message kinds are surfaced through `world_event` instead of failing.

signal connected()
signal disconnected(reason: String)
signal welcome(data: Dictionary)
signal world_tick(data: Dictionary)
signal character_sync(data: Dictionary)
signal system_log(message: String)
signal server_error(message: String)
signal world_event(kind: String, data: Dictionary)

enum State { IDLE, CONNECTING, JOINED, CLOSED }

## Localhost refusals can sit in CONNECTING for a while; keep the gate responsive.
const CONNECT_TIMEOUT_MS := 4200

var state: int = State.IDLE
var moves_sent: int = 0
var join_text: String = ""

var _socket: WebSocketPeer
var _url: String = ""
var _join_payload: Dictionary = {}
var _join_sent: bool = false
var _saw_open: bool = false
var _connect_started_ms: int = 0
var _closing_by_client: bool = false
var _last_close_code: int = 0
var _last_close_reason: String = ""


func connect_to(url: String, join_payload: Dictionary) -> void:
	_teardown()
	_url = url
	_join_payload = join_payload
	_join_sent = false
	_saw_open = false
	_closing_by_client = false
	_last_close_code = 0
	_last_close_reason = ""
	state = State.CONNECTING
	_connect_started_ms = Time.get_ticks_msec()
	_socket = WebSocketPeer.new()
	# Welcome carries the full NPC roster, so allow a generous inbound buffer.
	_socket.inbound_buffer_size = 8 * 1024 * 1024
	_socket.outbound_buffer_size = 2 * 1024 * 1024
	_socket.max_queued_packets = 4096
	var err := _socket.connect_to_url(url)
	if err != OK:
		_fail("Could not open WebSocket to %s (error %d)" % [url, err])


func disconnect_gracefully() -> void:
	_closing_by_client = true
	if _socket != null:
		var rs := _socket.get_ready_state()
		if rs == WebSocketPeer.STATE_OPEN or rs == WebSocketPeer.STATE_CONNECTING:
			_socket.close(1000, "client disconnect")
			_socket.poll()
	_socket = null
	if state != State.IDLE and state != State.CLOSED:
		state = State.CLOSED
		disconnected.emit("Disconnected")


func is_open() -> bool:
	return _socket != null and _socket.get_ready_state() == WebSocketPeer.STATE_OPEN


func send_json(payload: Dictionary) -> bool:
	if not is_open():
		return false
	var err := _socket.send_text(JSON.stringify(payload))
	return err == OK


func send_move(pos: Dictionary, yaw: float) -> bool:
	var ok := send_json({"Move": {"pos": pos, "yaw": yaw}})
	if ok:
		moves_sent += 1
	return ok


func _process(_delta: float) -> void:
	if _socket == null:
		return
	_socket.poll()
	var rs := _socket.get_ready_state()
	match rs:
		WebSocketPeer.STATE_CONNECTING:
			if Time.get_ticks_msec() - _connect_started_ms > CONNECT_TIMEOUT_MS:
				_fail("Timed out connecting to %s — is tetra-server running?" % _url)
		WebSocketPeer.STATE_OPEN:
			if not _saw_open:
				_saw_open = true
				state = State.JOINED
				connected.emit()
			if not _join_sent and _socket != null:
				_join_sent = true
				join_text = JSON.stringify(_join_payload)
				var err := _socket.send_text(join_text)
				if err != OK:
					_fail("Could not send Join to server (error %d)" % err)
					return
			while _socket != null and _socket.get_available_packet_count() > 0:
				var packet := _socket.get_packet()
				_handle_text(packet.get_string_from_utf8())
		WebSocketPeer.STATE_CLOSING:
			pass
		WebSocketPeer.STATE_CLOSED:
			var code := _socket.get_close_code()
			var reason := _socket.get_close_reason()
			var was_open := _saw_open
			_socket = null
			if _closing_by_client:
				return
			if state == State.CLOSED or state == State.IDLE:
				return
			state = State.CLOSED
			if was_open:
				var why := "Connection closed by server"
				if reason != "":
					why += " — %s" % reason
				elif code > 0:
					why += " (code %d)" % code
				disconnected.emit(why)
			else:
				_fail("Could not connect to %s — is tetra-server running?" % _url)


func _handle_text(text: String) -> void:
	var parsed: Variant = JSON.parse_string(text)
	if typeof(parsed) != TYPE_DICTIONARY:
		server_error.emit("Received a malformed message from the server")
		return
	var envelope: Dictionary = parsed
	if envelope.is_empty():
		return
	var kind := str(envelope.keys()[0])
	var body_variant: Variant = envelope[kind]
	var body: Dictionary = body_variant if typeof(body_variant) == TYPE_DICTIONARY else {}
	match kind:
		"Welcome":
			welcome.emit(body)
		"WorldTick":
			world_tick.emit(body)
		"CharacterSync":
			character_sync.emit(body)
		"SystemLog":
			system_log.emit(str(body.get("message", "")))
		"Error":
			server_error.emit(str(body.get("message", "Unknown server error")))
		_:
			world_event.emit(kind, body)


func _fail(reason: String) -> void:
	if _socket != null:
		_closing_by_client = true
		_socket.close()
		_socket = null
	if state == State.CLOSED:
		return
	state = State.CLOSED
	disconnected.emit(reason)


func _teardown() -> void:
	if _socket != null:
		_closing_by_client = true
		var rs := _socket.get_ready_state()
		if rs == WebSocketPeer.STATE_OPEN or rs == WebSocketPeer.STATE_CONNECTING:
			_socket.close(1000, "reconnecting")
		_socket = null
	_last_close_code = 0
	_last_close_reason = ""
	state = State.IDLE
