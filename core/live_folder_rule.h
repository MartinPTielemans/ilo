#ifndef BROWSER_CORE_LIVE_FOLDER_RULE_H_
#define BROWSER_CORE_LIVE_FOLDER_RULE_H_

#include <stddef.h>
#include <stdint.h>

#include <map>
#include <optional>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "base/functional/callback.h"
#include "base/time/time.h"
#include "url/gurl.h"

namespace browser_core::live_folder {

inline constexpr char kSite[] = "https://github.com";

inline constexpr size_t kMaxBytes = 256 * 1024;
inline constexpr size_t kMaxRows = 25;
inline constexpr size_t kMaxTitle = 300;
inline constexpr size_t kMaxRepo = 160;
inline constexpr base::TimeDelta kFloor = base::Minutes(2);
inline constexpr size_t kMaxDepth = 9;

enum class List { kReviewRequests = 0, kCreated = 1 };
enum class State { kOpen = 0, kDraft = 1 };

struct Item {
  List list = List::kReviewRequests;
  std::string repo;
  uint32_t number = 0;
  std::string title;
  State state = State::kOpen;

  bool operator==(const Item&) const = default;
};

struct Answer {
  bool signed_in = false;
  std::vector<Item> items;
};

enum class Kind { kAnswered = 0, kSignedOut = 1, kFailed = 2 };

struct Outcome {
  Kind kind = Kind::kFailed;
  std::vector<Item> items;
};

struct Kept {
  std::vector<std::optional<Answer>> answers;
  base::Time answered;
};

class SharedFetches {
 public:
  using Key = std::pair<std::string, int>;
  using Done = base::OnceCallback<void(const Kept&)>;

  SharedFetches();
  SharedFetches(const SharedFetches&) = delete;
  SharedFetches& operator=(const SharedFetches&) = delete;
  ~SharedFetches();

  void Ask(const Key& key, bool refresh, base::OnceClosure start, Done done);

  void Ended(const Key& key, std::vector<std::optional<Answer>> answers);

 private:
  struct Shared {
    Shared();
    Shared(Shared&&);
    ~Shared();

    bool under_way = false;
    std::vector<Done> waiting;
    std::optional<Kept> last;
    base::TimeTicks ended;
  };
  std::map<Key, Shared> shared_;
};

Outcome OutcomeOf(const std::vector<std::optional<Answer>>& answers,
                  std::string_view asked,
                  std::string_view now);

GURL ListUrl(List list);

std::optional<Answer> Parse(std::string_view body, List list);

std::string PlainTitle(std::string_view title);

}

#endif
