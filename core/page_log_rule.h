#ifndef BROWSER_CORE_PAGE_LOG_RULE_H_
#define BROWSER_CORE_PAGE_LOG_RULE_H_

#include <stddef.h>
#include <stdint.h>

#include <deque>
#include <map>
#include <string>
#include <string_view>

#include "url/gurl.h"

namespace browser_core {

void PageLogsSpacesChanged();

namespace page_log {

bool Kept(std::string_view name);

std::string Trimmed(const GURL& url);

bool Failed(int net_error, int status);

inline constexpr size_t kMostRequests = 200;
inline constexpr size_t kMostMessages = 500;
inline constexpr size_t kMostMessageBytes = 8 * 1024;
inline constexpr size_t kMostBodyBytes = 64 * 1024;
inline constexpr size_t kMostBytes = 1024 * 1024;

using Headers = std::map<std::string, std::string>;

struct Request {
  std::string method;
  GURL url;
  int status = 0;
  int net_error = 0;
  std::string error;
};

struct Message {
  std::string level;
  std::string text;
  std::string source;
  int line = 0;
};

struct Detail {
  GURL url;
  int status = 0;
  Headers request_headers;
  Headers response_headers;
  std::string body;
  bool body_base64 = false;
};

class Log {
 public:
  Log();
  ~Log();
  Log(const Log&) = delete;
  Log& operator=(const Log&) = delete;

  void NewPage(bool developer_mode);
  void SetDeveloperMode(bool on);
  bool developer_mode() const { return developer_mode_; }
  bool WantsSession() const { return developer_mode_; }

  void Add(Request request);
  void Add(Message message);
  void Add(const std::string& id, Detail detail);
  void Body(const std::string& id, std::string body, bool base64);
  bool HasDetail(const std::string& id) const;

  std::string Json() const;

 private:
  void Fit();
  static size_t SizeOf(const Request& request);
  static size_t SizeOf(const Message& message);
  static size_t SizeOf(const Detail& detail);

  bool developer_mode_ = false;
  std::deque<Request> requests_;
  std::deque<Message> console_;
  std::deque<std::pair<std::string, Detail>> details_;
  size_t bytes_ = 0;
  size_t dropped_requests_ = 0;
  size_t dropped_messages_ = 0;
};

}

}

#endif
