#include <airbus/embedded_listener.h>

#include <esp_system.h>

namespace airbus {
namespace {

void b64_encode(const uint8_t *in, size_t len, char *out) {
  static const char *tbl =
      "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
  size_t o = 0;
  size_t i = 0;
  while (i + 2 < len) {
    const uint32_t n =
        ((uint32_t)in[i] << 16) | ((uint32_t)in[i + 1] << 8) | in[i + 2];
    out[o++] = tbl[(n >> 18) & 63];
    out[o++] = tbl[(n >> 12) & 63];
    out[o++] = tbl[(n >> 6) & 63];
    out[o++] = tbl[n & 63];
    i += 3;
  }
  if (i < len) {
    uint32_t n = (uint32_t)in[i] << 16;
    out[o++] = tbl[(n >> 18) & 63];
    if (i + 1 < len) {
      n |= (uint32_t)in[i + 1] << 8;
      out[o++] = tbl[(n >> 12) & 63];
      out[o++] = tbl[(n >> 6) & 63];
      out[o++] = '=';
    } else {
      out[o++] = tbl[(n >> 12) & 63];
      out[o++] = '=';
      out[o++] = '=';
    }
  }
  out[o] = '\0';
}

}  // namespace

void EmbeddedEventListener::set_on_event(EmbeddedOnEventFn cb, void *user_data) {
  on_event_ = cb;
  user_data_ = user_data;
}

void EmbeddedEventListener::fill_mask_(uint8_t mask[4]) {
  for (int i = 0; i < 4; i++) {
    mask[i] = (uint8_t)(esp_random() & 0xFF);
  }
}

bool EmbeddedEventListener::connect(const char *host, uint16_t port,
                                    const char *path) {
  close();
  if (host == nullptr || host[0] == '\0') {
    return false;
  }
  host_ = host;
  port_ = port;
  client_.setTimeout(timeout_ms_ / 1000);
  if (!client_.connect(host_.c_str(), port_)) {
    return false;
  }
  String err;
  if (!handshake_(path ? path : "/ws", err)) {
    close();
    return false;
  }
  String hello;
  if (!recv_text_(hello, timeout_ms_) || hello.length() == 0) {
    close();
    return false;
  }
  JsonDocument doc;
  if (deserializeJson(doc, hello) || doc["session_id"].isNull()) {
    close();
    return false;
  }
  session_id_ = doc["session_id"].as<String>();
  if (session_id_.length() == 0) {
    close();
    return false;
  }
  return true;
}

void EmbeddedEventListener::close() {
  if (client_.connected()) {
    send_control_(0x8, nullptr, 0);
  }
  client_.stop();
  session_id_ = "";
  rx_buf_ = "";
}

bool EmbeddedEventListener::handshake_(const char *path, String &err) {
  uint8_t raw[16];
  for (int i = 0; i < 16; i++) {
    raw[i] = (uint8_t)(esp_random() & 0xFF);
  }
  char key[32];
  b64_encode(raw, 16, key);

  String req;
  req.reserve(192);
  req += "GET ";
  req += path;
  req += " HTTP/1.1\r\nHost: ";
  req += host_;
  req += ':';
  req += String(port_);
  req += "\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n";
  req += "Sec-WebSocket-Key: ";
  req += key;
  req += "\r\nSec-WebSocket-Version: 13\r\n\r\n";

  if (client_.print(req) != (int)req.length()) {
    err = "ws_handshake_send";
    return false;
  }

  String header;
  header.reserve(256);
  const uint32_t start = millis();
  while (millis() - start < timeout_ms_) {
    while (client_.available()) {
      header += (char)client_.read();
      if (header.length() > 2048) {
        err = "ws_handshake_too_large";
        return false;
      }
      if (header.indexOf("\r\n\r\n") >= 0) {
        goto have_headers;
      }
    }
    if (!client_.connected()) {
      err = "ws_handshake_closed";
      return false;
    }
    delay(1);
  }
  err = "ws_handshake_timeout";
  return false;

have_headers:
  if (header.indexOf("101") < 0) {
    err = "ws_handshake_not_101";
    return false;
  }
  const int split = header.indexOf("\r\n\r\n");
  if (split >= 0 && (size_t)split + 4 < header.length()) {
    rx_buf_ = header.substring(split + 4);
  } else {
    rx_buf_ = "";
  }
  return true;
}

void EmbeddedEventListener::send_control_(uint8_t opcode, const uint8_t *payload,
                                          size_t n) {
  if (!client_.connected() || n > 125) {
    return;
  }
  uint8_t mask[4];
  fill_mask_(mask);
  uint8_t hdr[6];
  hdr[0] = 0x80 | opcode;
  hdr[1] = 0x80 | (uint8_t)n;
  memcpy(hdr + 2, mask, 4);
  client_.write(hdr, 6);
  for (size_t i = 0; i < n; i++) {
    const uint8_t b = payload[i] ^ mask[i % 4];
    client_.write(&b, 1);
  }
}

bool EmbeddedEventListener::send_text_(const String &text) {
  if (!client_.connected()) {
    return false;
  }
  const size_t n = text.length();
  uint8_t mask[4];
  fill_mask_(mask);

  uint8_t hdr[14];
  size_t hlen = 2;
  hdr[0] = 0x81;  // FIN + text
  if (n < 126) {
    hdr[1] = 0x80 | (uint8_t)n;
  } else if (n < 65536) {
    hdr[1] = 0x80 | 126;
    hdr[2] = (uint8_t)((n >> 8) & 0xFF);
    hdr[3] = (uint8_t)(n & 0xFF);
    hlen = 4;
  } else {
    return false;
  }
  memcpy(hdr + hlen, mask, 4);
  hlen += 4;
  if (client_.write(hdr, hlen) != hlen) {
    return false;
  }
  for (size_t i = 0; i < n; i++) {
    const uint8_t b = ((uint8_t)text[i]) ^ mask[i % 4];
    if (client_.write(&b, 1) != 1) {
      return false;
    }
  }
  return true;
}

bool EmbeddedEventListener::read_exact_(uint8_t *dst, size_t n,
                                        uint32_t wait_ms) {
  size_t got = 0;
  const uint32_t start = millis();
  while (got < n) {
    while (rx_buf_.length() > 0 && got < n) {
      dst[got++] = (uint8_t)rx_buf_[0];
      rx_buf_.remove(0, 1);
    }
    if (got == n) {
      return true;
    }
    while (client_.available() && got < n) {
      dst[got++] = (uint8_t)client_.read();
    }
    if (got == n) {
      return true;
    }
    if (!client_.connected() && !client_.available() && rx_buf_.length() == 0) {
      return false;
    }
    if (millis() - start >= wait_ms) {
      return false;
    }
    delay(1);
  }
  return true;
}

bool EmbeddedEventListener::read_frame_(uint8_t &opcode, String &payload,
                                        uint32_t wait_ms) {
  uint8_t hdr[2];
  if (!read_exact_(hdr, 2, wait_ms)) {
    return false;
  }
  opcode = hdr[0] & 0x0F;
  const bool masked = (hdr[1] & 0x80) != 0;
  size_t length = hdr[1] & 0x7F;
  if (length == 126) {
    uint8_t ext[2];
    if (!read_exact_(ext, 2, wait_ms)) {
      return false;
    }
    length = ((size_t)ext[0] << 8) | ext[1];
  } else if (length == 127) {
    uint8_t ext[8];
    if (!read_exact_(ext, 8, wait_ms)) {
      return false;
    }
    length = 0;
    for (int i = 0; i < 8; i++) {
      length = (length << 8) | ext[i];
    }
  }
  if (length > max_body_) {
    return false;
  }
  uint8_t mask[4] = {0, 0, 0, 0};
  if (masked) {
    if (!read_exact_(mask, 4, wait_ms)) {
      return false;
    }
  }
  payload = "";
  payload.reserve(length);
  for (size_t i = 0; i < length; i++) {
    uint8_t b;
    if (!read_exact_(&b, 1, wait_ms)) {
      return false;
    }
    if (masked) {
      b ^= mask[i % 4];
    }
    payload += (char)b;
  }
  return true;
}

bool EmbeddedEventListener::recv_text_(String &out, uint32_t wait_ms) {
  const uint32_t start = millis();
  while (millis() - start < wait_ms) {
    uint8_t opcode = 0;
    String payload;
    const uint32_t remaining = wait_ms - (millis() - start);
    if (!read_frame_(opcode, payload, remaining == 0 ? 1 : remaining)) {
      return false;
    }
    if (opcode == 0x1) {
      out = payload;
      return true;
    }
    if (opcode == 0x8) {
      close();
      return false;
    }
    if (opcode == 0x9) {
      send_control_(0xA, (const uint8_t *)payload.c_str(), payload.length());
      continue;
    }
    // ignore pong / binary / continuation
  }
  return false;
}

void EmbeddedEventListener::handle_text_(const String &text) {
  JsonDocument doc;
  if (deserializeJson(doc, text)) {
    return;
  }
  const char *method = doc["method"] | "";
  const bool has_id = !doc["id"].isNull();

  JsonDocument resp;
  resp["jsonrpc"] = "2.0";
  if (has_id) {
    resp["id"] = doc["id"];
  }

  if (strcmp(method, "on_event") != 0) {
    if (has_id) {
      resp["error"]["code"] = -32601;
      resp["error"]["message"] = "method not found";
      String out;
      serializeJson(resp, out);
      send_text_(out);
    }
    return;
  }

  ListenerEventParams params;
  String err;
  if (!doc["params"].is<JsonObjectConst>() ||
      !fromJson(doc["params"].as<JsonObjectConst>(), params, err)) {
    if (has_id) {
      resp["error"]["code"] = -32602;
      resp["error"]["message"] = err.length() ? err.c_str() : "invalid params";
      String out;
      serializeJson(resp, out);
      send_text_(out);
    }
    return;
  }

  if (on_event_) {
    on_event_(params, user_data_);
  }

  if (has_id) {
    resp["result"]["status"] = "ok";
    String out;
    serializeJson(resp, out);
    send_text_(out);
  }
}

void EmbeddedEventListener::poll() {
  if (!client_.connected()) {
    return;
  }
  // Non-blocking-ish: drain whatever is ready without long waits.
  while (client_.available() || rx_buf_.length() >= 2) {
    uint8_t opcode = 0;
    String payload;
    if (!read_frame_(opcode, payload, 20)) {
      break;
    }
    if (opcode == 0x1) {
      handle_text_(payload);
      continue;
    }
    if (opcode == 0x8) {
      close();
      return;
    }
    if (opcode == 0x9) {
      send_control_(0xA, (const uint8_t *)payload.c_str(), payload.length());
      continue;
    }
  }
}

}  // namespace airbus
