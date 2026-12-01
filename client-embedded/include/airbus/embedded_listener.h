#pragma once

/**
 * Poll-based Airbus WebSocket push listener (on_event).
 * Opens GET /ws, reads session_id hello, then dispatches frames in poll().
 * No std::thread; call poll() from the app loop.
 */

#include <Arduino.h>
#include <ArduinoJson.h>
#include <WiFiClient.h>

#include <airbus/payloads.h>

namespace airbus {

/** Called for each on_event. Ack is sent after the callback returns. */
using EmbeddedOnEventFn = void (*)(const ListenerEventParams &params,
                                   void *user_data);

class EmbeddedEventListener {
 public:
  EmbeddedEventListener() = default;
  ~EmbeddedEventListener() { close(); }

  EmbeddedEventListener(const EmbeddedEventListener &) = delete;
  EmbeddedEventListener &operator=(const EmbeddedEventListener &) = delete;

  void set_on_event(EmbeddedOnEventFn cb, void *user_data = nullptr);
  void set_max_body(size_t max_body) { max_body_ = max_body; }
  void set_timeout_ms(uint32_t timeout_ms) { timeout_ms_ = timeout_ms; }

  /**
   * Connect to `ws://host:port/path` (plain WS; TLS/`wss` is Ingress's job).
   * On success, `session_id()` is set from the daemon hello frame.
   */
  bool connect(const char *host, uint16_t port, const char *path = "/ws");
  void close();

  bool connected() const { return client_.connected(); }
  const String &session_id() const { return session_id_; }
  const String &host() const { return host_; }
  uint16_t port() const { return port_; }

  /** Read pending frames and dispatch on_event. Call from loop(). */
  void poll();

 private:
  bool handshake_(const char *path, String &err);
  bool send_text_(const String &text);
  bool recv_text_(String &out, uint32_t wait_ms);
  bool read_exact_(uint8_t *dst, size_t n, uint32_t wait_ms);
  bool read_frame_(uint8_t &opcode, String &payload, uint32_t wait_ms);
  void send_control_(uint8_t opcode, const uint8_t *payload, size_t n);
  void handle_text_(const String &text);
  void fill_mask_(uint8_t mask[4]);

  WiFiClient client_;
  String host_;
  uint16_t port_ = 9098;
  String session_id_;
  String rx_buf_;
  size_t max_body_ = 4096 + 256;
  uint32_t timeout_ms_ = 8000;
  EmbeddedOnEventFn on_event_ = nullptr;
  void *user_data_ = nullptr;
};

}  // namespace airbus
