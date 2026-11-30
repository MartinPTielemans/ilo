#ifndef BROWSER_CORE_SYSTEM_ENGINE_COOKIES_H_
#define BROWSER_CORE_SYSTEM_ENGINE_COOKIES_H_

#include <vector>

#include "base/functional/callback.h"
#include "base/time/time.h"
#include "base/timer/timer.h"
#include "net/cookies/canonical_cookie.h"

namespace browser_core::system_engine {

enum class Store { kChromium, kSystem };

base::Time SetAt(const net::CanonicalCookie& cookie, Store store);

std::vector<net::CanonicalCookie> Newer(std::vector<net::CanonicalCookie> from,
                                        Store from_store,
                                        const std::vector<net::CanonicalCookie>& onto);

struct Arrival {
  bool browser_initiated = false;
  bool history = false;
  bool started_at_site = false;
  bool at_site = false;
};

bool CopiesSession(const Arrival& arrival);

class StoreWait {
 public:
  static constexpr base::TimeDelta kWait = base::Seconds(3);

  StoreWait();
  StoreWait(const StoreWait&) = delete;
  StoreWait& operator=(const StoreWait&) = delete;
  ~StoreWait();

  void Start(base::OnceCallback<void(bool answered)> go_on);
  void Answered();

 private:
  void GoOn(bool answered);

  base::OneShotTimer timer_;
  base::OnceCallback<void(bool)> go_on_;
};

}

#endif
