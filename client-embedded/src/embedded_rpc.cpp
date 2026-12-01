#include <airbus/embedded_rpc.h>

#include <WiFiClient.h>
#include <lwip/sockets.h>
#include <type_traits>

namespace airbus {

EmbeddedRpcClient::EmbeddedRpcClient(const char *host, uint16_t port,
                                     uint32_t timeout_ms)
    : host_(host ? host : ""),
      port_(port),
      http_mode_(true),
      timeout_ms_(timeout_ms) {}

void EmbeddedRpcClient::set_endpoint(const char *host, uint16_t port) {
  host_ = host ? host : "";
  port_ = port;
  http_mode_ = false;
  http_path_ = "/rpc";
}

void EmbeddedRpcClient::set_http_endpoint(const char *host, uint16_t port,
                                          const char *path) {
  host_ = host ? host : "";
  port_ = port;
  http_mode_ = true;
  http_path_ = (path && path[0]) ? path : "/rpc";
}

void EmbeddedRpcClient::set_timeout_ms(uint32_t timeout_ms) {
  timeout_ms_ = timeout_ms;
}

bool EmbeddedRpcClient::call_tcp_(const String &body, JsonDocument &result,
                                  String &err) {
  WiFiClient client;
  client.setTimeout(timeout_ms_ / 1000);
  if (!client.connect(host_.c_str(), port_)) {
    err = "connect_failed";
    return false;
  }

  if (client.print(body) != (int)body.length()) {
    client.stop();
    err = "send_failed";
    return false;
  }
  client.flush();

  int fd = client.fd();
  if (fd >= 0) {
    ::shutdown(fd, SHUT_WR);
  }

  String resp;
  resp.reserve(512);
  const uint32_t start = millis();
  while (millis() - start < timeout_ms_) {
    while (client.available()) {
      const char c = (char)client.read();
      if (c == '\n') {
        goto got_line;
      }
      resp += c;
      if (resp.length() > 4096) {
        client.stop();
        err = "resp_too_large";
        return false;
      }
    }
    if (!client.connected() && !client.available()) {
      break;
    }
    delay(1);
  }
got_line:
  client.stop();

  if (resp.length() == 0) {
    err = "empty_response";
    return false;
  }

  JsonDocument doc;
  if (deserializeJson(doc, resp)) {
    err = "bad_json";
    return false;
  }
  if (doc["error"].is<JsonObject>()) {
    err = doc["error"]["message"] | "rpc_error";
    return false;
  }
  result.clear();
  result.set(doc["result"]);
  return true;
}

bool EmbeddedRpcClient::call_http_(const String &body, JsonDocument &result,
                                   String &err) {
  WiFiClient client;
  client.setTimeout(timeout_ms_ / 1000);
  if (!client.connect(host_.c_str(), port_)) {
    err = "connect_failed";
    return false;
  }

  String req;
  req.reserve(body.length() + 160);
  req += "POST ";
  req += http_path_;
  req += " HTTP/1.1\r\nHost: ";
  req += host_;
  req += ':';
  req += String(port_);
  req += "\r\nContent-Type: application/json\r\nContent-Length: ";
  req += String(body.length());
  req += "\r\nConnection: close\r\n\r\n";
  req += body;

  if (client.print(req) != (int)req.length()) {
    client.stop();
    err = "send_failed";
    return false;
  }

  String raw;
  raw.reserve(512);
  const uint32_t start = millis();
  while (millis() - start < timeout_ms_) {
    while (client.available()) {
      raw += (char)client.read();
      if (raw.length() > 8192) {
        client.stop();
        err = "resp_too_large";
        return false;
      }
    }
    if (!client.connected() && !client.available()) {
      break;
    }
    delay(1);
  }
  client.stop();

  const int split = raw.indexOf("\r\n\r\n");
  if (split < 0) {
    err = "bad_http";
    return false;
  }
  const String status_line = raw.substring(0, raw.indexOf("\r\n"));
  if (status_line.indexOf("200") < 0) {
    err = "http_status";
    return false;
  }
  String resp = raw.substring(split + 4);
  resp.trim();
  if (resp.length() == 0) {
    err = "empty_response";
    return false;
  }

  JsonDocument doc;
  if (deserializeJson(doc, resp)) {
    err = "bad_json";
    return false;
  }
  if (doc["error"].is<JsonObject>()) {
    err = doc["error"]["message"] | "rpc_error";
    return false;
  }
  result.clear();
  result.set(doc["result"]);
  return true;
}

bool EmbeddedRpcClient::call(const char *method, JsonDocument *params,
                             JsonDocument &result, String &err) {
  if (host_.length() == 0 || method == nullptr) {
    err = "bad_args";
    return false;
  }

  JsonDocument req;
  req["jsonrpc"] = "2.0";
  req["id"] = next_id_++;
  req["method"] = method;
  if (params != nullptr) {
    req["params"] = *params;
  }

  String body;
  serializeJson(req, body);
  if (!http_mode_) {
    body += '\n';
    return call_tcp_(body, result, err);
  }
  return call_http_(body, result, err);
}

template <typename Params, typename Result>
bool EmbeddedRpcClient::invoke_object(const char *method, const Params &params,
                                      Result &result, String &err) {
  JsonDocument pdoc;
  if (!toJson(pdoc.to<JsonObject>(), params, err)) {
    return false;
  }
  JsonDocument rdoc;
  if (!call(method, &pdoc, rdoc, err)) {
    return false;
  }
  if constexpr (std::is_same_v<Result, AddResult> ||
                std::is_same_v<Result, PingResult>) {
    return fromJson(rdoc.as<JsonVariantConst>(), result, err);
  } else {
    if (!rdoc.is<JsonObjectConst>()) {
      err = "bad_result";
      return false;
    }
    return fromJson(rdoc.as<JsonObjectConst>(), result, err);
  }
}

template <typename Result>
bool EmbeddedRpcClient::invoke_no_params(const char *method, Result &result,
                                         String &err) {
  JsonDocument rdoc;
  if (!call(method, nullptr, rdoc, err)) {
    return false;
  }
  if constexpr (std::is_same_v<Result, PingResult> ||
                std::is_same_v<Result, AddResult>) {
    return fromJson(rdoc.as<JsonVariantConst>(), result, err);
  } else {
    if (!rdoc.is<JsonObjectConst>()) {
      err = "bad_result";
      return false;
    }
    return fromJson(rdoc.as<JsonObjectConst>(), result, err);
  }
}

bool EmbeddedRpcClient::ping(String &err) {
  PingResult result;
  if (!invoke_no_params("ping", result, err)) {
    return false;
  }
  if (result != "pong") {
    err = "unexpected_pong";
    return false;
  }
  return true;
}

bool EmbeddedRpcClient::add(const AddParams &params, AddResult &result,
                            String &err) {
  JsonDocument pdoc;
  if (!toJson(pdoc.to<JsonVariant>(), params, err)) {
    return false;
  }
  JsonDocument rdoc;
  if (!call("add", &pdoc, rdoc, err)) {
    return false;
  }
  return fromJson(rdoc.as<JsonVariantConst>(), result, err);
}

bool EmbeddedRpcClient::create_queue(const CreateQueueParams &params,
                                     CreateQueueResult &result, String &err) {
  return invoke_object("create_queue", params, result, err);
}

bool EmbeddedRpcClient::delete_queue(const DeleteQueueParams &params,
                                     DeleteQueueResult &result, String &err) {
  return invoke_object("delete_queue", params, result, err);
}

bool EmbeddedRpcClient::post_event(const PostEventParams &params,
                                   PostEventResult &result, String &err) {
  return invoke_object("post_event", params, result, err);
}

bool EmbeddedRpcClient::list_queues(ListQueuesResult &result, String &err) {
  return invoke_no_params("list_queues", result, err);
}

bool EmbeddedRpcClient::peek_events(const PeekEventsParams &params,
                                    PeekEventsResult &result, String &err) {
  return invoke_object("peek_events", params, result, err);
}

bool EmbeddedRpcClient::attach_listener(const AttachListenerParams &params,
                                        AttachListenerResult &result,
                                        String &err) {
  return invoke_object("attach_listener", params, result, err);
}

bool EmbeddedRpcClient::detach_listener(const DetachListenerParams &params,
                                        DetachListenerResult &result,
                                        String &err) {
  return invoke_object("detach_listener", params, result, err);
}

bool EmbeddedRpcClient::list_listeners(const ListListenersParams &params,
                                       ListListenersResult &result,
                                       String &err) {
  return invoke_object("list_listeners", params, result, err);
}

bool EmbeddedRpcClient::queue_ready(const QueueReadyParams &params,
                                    QueueReadyResult &result, String &err) {
  return invoke_object("queue_ready", params, result, err);
}

bool EmbeddedRpcClient::listener_is_active(const char *queue,
                                           const char *listener_id,
                                           bool &found_active, String &err) {
  if (listener_id == nullptr || listener_id[0] == '\0') {
    found_active = false;
    return true;
  }
  ListListenersParams params;
  if (queue != nullptr && queue[0] != '\0') {
    params.has_queue = true;
    params.queue = queue;
  }
  ListListenersResult result;
  if (!list_listeners(params, result, err)) {
    return false;
  }
  found_active = false;
  for (const Listener &li : result.listeners) {
    if (li.id != listener_id) {
      continue;
    }
    found_active = li.active;
    return true;
  }
  return true;
}

}  // namespace airbus
