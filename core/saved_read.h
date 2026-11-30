#ifndef BROWSER_CORE_SAVED_READ_H_
#define BROWSER_CORE_SAVED_READ_H_

#include <cstddef>
#include <cstdint>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "base/functional/callback.h"
#include "base/memory/scoped_refptr.h"
#include "base/memory/weak_ptr.h"
#include "url/gurl.h"

namespace net {
struct RedirectInfo;
}

namespace network {
class SharedURLLoaderFactory;
class SimpleURLLoader;
namespace mojom {
class URLResponseHead;
}
}

namespace browser_core {

struct SavedReadAnswer {
  int status = 0;
  std::string url;
  std::string redirect;
  std::string type;
  std::string body;
  bool cut = false;
  std::string error;
};

class SavedReads {
 public:
  using Done = base::OnceCallback<void(const SavedReadAnswer&)>;

  explicit SavedReads(scoped_refptr<network::SharedURLLoaderFactory> factory);
  SavedReads(const SavedReads&) = delete;
  SavedReads& operator=(const SavedReads&) = delete;
  ~SavedReads();

  void Read(const GURL& url, size_t max_bytes, int64_t timeout_ms, Done done);

  void EndAll(const std::string& why);

  size_t Reading() const { return reads_.size(); }

 private:
  struct Under {
    Under();
    Under(Under&&);
    Under& operator=(Under&&);
    ~Under();

    GURL asked;
    std::unique_ptr<network::SimpleURLLoader> loader;
    Done done;
  };

  void Redirected(uint64_t read,
                  const GURL& from,
                  const net::RedirectInfo& redirect,
                  const network::mojom::URLResponseHead& head,
                  std::vector<std::string>* removed_headers);
  void Answered(uint64_t read, std::optional<std::string> body);

  scoped_refptr<network::SharedURLLoaderFactory> factory_;
  std::map<uint64_t, Under> reads_;
  uint64_t last_ = 0;
  base::WeakPtrFactory<SavedReads> weak_{this};
};

}

#endif
