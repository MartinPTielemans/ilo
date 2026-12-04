#include "browser_core/sync_trouble.h"

#include <cstdint>
#include <iterator>
#include <limits>
#include <set>
#include <string>
#include <string_view>
#include <vector>

#include "base/strings/string_number_conversions.h"
#include "components/sync/base/data_type.h"
#include "components/sync/engine/events/get_updates_response_event.h"
#include "components/sync/engine/polling_constants.h"
#include "components/sync/protocol/sync.pb.h"
#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core::sync_trouble {
namespace {

using syncer::SyncerError;

const base::Time kStart = base::Time::FromMillisecondsSinceUnixEpoch(1'700'000'000'000);

bc_sync_activity Shown(const Cycles& cycles) {
  bc_sync_activity activity = {};
  cycles.Read(&activity);
  return activity;
}

bool End(Cycles& cycles, int trouble, base::Time at, const Refused& refused = Refused()) {
  return cycles.Ended(trouble, refused, at, at);
}

Refused Of(int kind, int count) {
  Refused refused;
  for (int i = 0; i < count; ++i) {
    refused.Add(kind);
  }
  return refused;
}

base::DictValue Downloaded(syncer::DataTypeSet types) {
  sync_pb::ClientToServerResponse response;
  for (syncer::DataType type : types) {
    response.mutable_get_updates()->add_new_progress_marker()->set_data_type_id(
        syncer::GetSpecificsFieldNumberFromDataType(type));
  }
  return syncer::GetUpdatesResponseEvent(base::Time(), response, SyncerError::Success())
      .ToValue(false);
}

TEST(SyncTroubleTest, ADownloadSaysWhetherItAnsweredSpacesAndDevices) {
  EXPECT_EQ(Answered(Downloaded({syncer::ILO_SPACE, syncer::DEVICE_INFO, syncer::BOOKMARKS})),
            syncer::DataTypeSet({syncer::ILO_SPACE, syncer::DEVICE_INFO}));
  EXPECT_EQ(Answered(Downloaded({syncer::BOOKMARKS})), syncer::DataTypeSet());
  EXPECT_EQ(Answered(Downloaded({})), syncer::DataTypeSet());
  EXPECT_EQ(Answered(base::DictValue()), syncer::DataTypeSet());
}

TEST(SyncTroubleTest, EachErrorIsItsKind) {
  const SyncerError ok = SyncerError::Success();
  const Refused none;
  EXPECT_EQ(Classify(ok, ok, none), BC_SYNC_TROUBLE_NONE);
  EXPECT_EQ(Classify(SyncerError::NetworkError(-106), ok, none), BC_SYNC_TROUBLE_OFFLINE);
  EXPECT_EQ(Classify(SyncerError::HttpError(net::HTTP_INTERNAL_SERVER_ERROR), ok, none),
            BC_SYNC_TROUBLE_SERVER);
  EXPECT_EQ(Classify(SyncerError::HttpError(net::HTTP_BAD_GATEWAY), ok, none),
            BC_SYNC_TROUBLE_SERVER);
  EXPECT_EQ(Classify(SyncerError::HttpError(net::HTTP_UNAUTHORIZED), ok, none),
            BC_SYNC_TROUBLE_SIGN_IN);
  EXPECT_EQ(Classify(SyncerError::ProtocolViolationError(), ok, none), BC_SYNC_TROUBLE_SERVER);
  EXPECT_EQ(Classify(SyncerError::ProtocolError(syncer::THROTTLED), ok, none),
            BC_SYNC_TROUBLE_THROTTLED);
  EXPECT_EQ(Classify(SyncerError::ProtocolError(syncer::NOT_MY_BIRTHDAY), ok, none),
            BC_SYNC_TROUBLE_SERVER);
  EXPECT_EQ(Classify(ok, SyncerError::NetworkError(-106), none), BC_SYNC_TROUBLE_OFFLINE);
  EXPECT_EQ(Classify(ok, SyncerError::ProtocolError(syncer::CONFLICT), none),
            BC_SYNC_TROUBLE_NONE);
  EXPECT_EQ(Classify(ok, SyncerError::ProtocolError(syncer::TRANSIENT_ERROR), none),
            BC_SYNC_TROUBLE_SERVER);
  const Refused three = Of(BC_SYNC_KIND_SPACES, 3);
  EXPECT_EQ(Classify(ok, SyncerError::ProtocolError(syncer::TRANSIENT_ERROR), three),
            BC_SYNC_TROUBLE_REFUSED);
  EXPECT_EQ(Classify(ok, SyncerError::ProtocolError(syncer::INVALID_MESSAGE), three),
            BC_SYNC_TROUBLE_REFUSED);
  EXPECT_EQ(Classify(SyncerError::NetworkError(-106),
                     SyncerError::ProtocolError(syncer::TRANSIENT_ERROR), three),
            BC_SYNC_TROUBLE_OFFLINE);
}

TEST(SyncTroubleTest, KindsAreSettingsNames) {
  EXPECT_EQ(KindOfField("ilo_space"), BC_SYNC_KIND_SPACES);
  EXPECT_EQ(KindOfField("bookmark"), BC_SYNC_KIND_BOOKMARKS);
  EXPECT_EQ(KindOfField("password"), BC_SYNC_KIND_PASSWORDS);
  EXPECT_EQ(KindOfField("session"), BC_SYNC_KIND_OPEN_TABS);
  EXPECT_EQ(KindOfField("ilo_setting"), BC_SYNC_KIND_SETTINGS);
  EXPECT_EQ(KindOfField("preference"), BC_SYNC_KIND_SETTINGS);
  EXPECT_EQ(KindOfField("extension"), BC_SYNC_KIND_EXTENSIONS);
  EXPECT_EQ(KindOfField("device_info"), BC_SYNC_KIND_OTHER);
  EXPECT_EQ(Of(BC_SYNC_KIND_BOOKMARKS, 2).kind(), BC_SYNC_KIND_BOOKMARKS);
  Refused mixed = Of(BC_SYNC_KIND_BOOKMARKS, 2);
  mixed.Add(BC_SYNC_KIND_PASSWORDS);
  EXPECT_EQ(mixed.count(), 3);
  EXPECT_EQ(mixed.kind(), BC_SYNC_KIND_OTHER);
}

TEST(SyncTroubleTest, AMissedCycleShowsNothing) {
  Cycles cycles;
  EXPECT_FALSE(End(cycles, BC_SYNC_TROUBLE_OFFLINE, kStart));
  EXPECT_FALSE(End(cycles, BC_SYNC_TROUBLE_OFFLINE, kStart + base::Seconds(30)));
  EXPECT_EQ(Shown(cycles).trouble, BC_SYNC_TROUBLE_NONE);
  EXPECT_FALSE(End(cycles, BC_SYNC_TROUBLE_NONE, kStart + base::Seconds(60)));
  EXPECT_FALSE(End(cycles, BC_SYNC_TROUBLE_SERVER, kStart + base::Seconds(90)));
  EXPECT_FALSE(End(cycles, BC_SYNC_TROUBLE_SERVER, kStart + base::Seconds(100)));
  EXPECT_EQ(Shown(cycles).trouble, BC_SYNC_TROUBLE_NONE);
}

TEST(SyncTroubleTest, ThreeInARowShowSinceTheFirst) {
  Cycles cycles;
  End(cycles, BC_SYNC_TROUBLE_OFFLINE, kStart);
  End(cycles, BC_SYNC_TROUBLE_OFFLINE, kStart + base::Seconds(10));
  EXPECT_TRUE(End(cycles, BC_SYNC_TROUBLE_SERVER, kStart + base::Seconds(20)));
  bc_sync_activity shown = Shown(cycles);
  EXPECT_EQ(shown.trouble, BC_SYNC_TROUBLE_SERVER);
  EXPECT_EQ(shown.since, kStart.InMillisecondsFSinceUnixEpoch());
  EXPECT_EQ(shown.refused, 0);
  EXPECT_FALSE(End(cycles, BC_SYNC_TROUBLE_SERVER, kStart + base::Seconds(40)));
  EXPECT_TRUE(End(cycles, BC_SYNC_TROUBLE_NONE, kStart + base::Seconds(80)));
  shown = Shown(cycles);
  EXPECT_EQ(shown.trouble, BC_SYNC_TROUBLE_NONE);
  EXPECT_EQ(shown.since, 0);
}

TEST(SyncTroubleTest, TwoMinutesOfFailuresShow) {
  Cycles cycles;
  End(cycles, BC_SYNC_TROUBLE_OFFLINE, kStart);
  EXPECT_FALSE(End(cycles, BC_SYNC_TROUBLE_OFFLINE, kStart + base::Seconds(119)));
  Cycles later;
  End(later, BC_SYNC_TROUBLE_OFFLINE, kStart);
  EXPECT_TRUE(End(later, BC_SYNC_TROUBLE_OFFLINE, kStart + base::Minutes(2)));
  EXPECT_EQ(Shown(later).trouble, BC_SYNC_TROUBLE_OFFLINE);
}

TEST(SyncTroubleTest, ASleepBetweenFailuresStartsTheRunAgain) {
  Cycles cycles;
  End(cycles, BC_SYNC_TROUBLE_OFFLINE, kStart);
  const base::Time woke = kStart + base::Hours(8);
  EXPECT_FALSE(End(cycles, BC_SYNC_TROUBLE_OFFLINE, woke));
  EXPECT_EQ(Shown(cycles).trouble, BC_SYNC_TROUBLE_NONE);
  EXPECT_FALSE(End(cycles, BC_SYNC_TROUBLE_OFFLINE, woke + base::Seconds(1)));
  EXPECT_TRUE(End(cycles, BC_SYNC_TROUBLE_OFFLINE, woke + base::Seconds(3)));
  const bc_sync_activity shown = Shown(cycles);
  EXPECT_EQ(shown.trouble, BC_SYNC_TROUBLE_OFFLINE);
  EXPECT_EQ(shown.since, woke.InMillisecondsFSinceUnixEpoch());
}

TEST(SyncTroubleTest, TheLongestRetryWaitKeepsTheRun) {
  Cycles cycles;
  End(cycles, BC_SYNC_TROUBLE_SERVER, kStart);
  const base::Time next = kStart + syncer::kMaxBackoffTime;
  EXPECT_TRUE(cycles.Ended(BC_SYNC_TROUBLE_SERVER, Refused(), next, next + base::Seconds(2)));
  EXPECT_EQ(Shown(cycles).since, kStart.InMillisecondsFSinceUnixEpoch());
}

TEST(SyncTroubleTest, ARefusalSaysHowManyOfWhat) {
  Cycles cycles;
  const Refused two = Of(BC_SYNC_KIND_SPACES, 2);
  End(cycles, BC_SYNC_TROUBLE_REFUSED, kStart, two);
  End(cycles, BC_SYNC_TROUBLE_REFUSED, kStart + base::Seconds(30), two);
  EXPECT_TRUE(
      End(cycles, BC_SYNC_TROUBLE_REFUSED, kStart + base::Seconds(60), Of(BC_SYNC_KIND_SPACES, 3)));
  bc_sync_activity shown = Shown(cycles);
  EXPECT_EQ(shown.trouble, BC_SYNC_TROUBLE_REFUSED);
  EXPECT_EQ(shown.refused, 3);
  EXPECT_EQ(shown.refused_kind, BC_SYNC_KIND_SPACES);
  EXPECT_TRUE(End(cycles, BC_SYNC_TROUBLE_OFFLINE, kStart + base::Seconds(90)));
  shown = Shown(cycles);
  EXPECT_EQ(shown.trouble, BC_SYNC_TROUBLE_OFFLINE);
  EXPECT_EQ(shown.refused, 0);
  EXPECT_EQ(shown.since, kStart.InMillisecondsFSinceUnixEpoch());
}

TEST(SyncTroubleTest, ThrottledShowsAtOnce) {
  Cycles cycles;
  End(cycles, BC_SYNC_TROUBLE_OFFLINE, kStart);
  End(cycles, BC_SYNC_TROUBLE_OFFLINE, kStart + base::Seconds(10));
  EXPECT_TRUE(End(cycles, BC_SYNC_TROUBLE_THROTTLED, kStart + base::Seconds(20)));
  EXPECT_EQ(Shown(cycles).trouble, BC_SYNC_TROUBLE_THROTTLED);
  EXPECT_EQ(Shown(cycles).since, 0);
  EXPECT_FALSE(End(cycles, BC_SYNC_TROUBLE_OFFLINE, kStart + base::Seconds(30)));
  EXPECT_EQ(Shown(cycles).trouble, BC_SYNC_TROUBLE_THROTTLED);
  EXPECT_TRUE(End(cycles, BC_SYNC_TROUBLE_NONE, kStart + base::Seconds(40)));
  EXPECT_EQ(Shown(cycles).trouble, BC_SYNC_TROUBLE_NONE);
}

TEST(SyncTroubleTest, ResetForgetsTheRun) {
  Cycles cycles;
  for (int i = 0; i < 3; ++i) {
    End(cycles, BC_SYNC_TROUBLE_SIGN_IN, kStart + base::Seconds(i));
  }
  EXPECT_EQ(Shown(cycles).trouble, BC_SYNC_TROUBLE_SIGN_IN);
  cycles.Reset();
  EXPECT_EQ(Shown(cycles).trouble, BC_SYNC_TROUBLE_NONE);
  EXPECT_FALSE(End(cycles, BC_SYNC_TROUBLE_SIGN_IN, kStart + base::Seconds(9)));
}

TEST(SyncTroubleTest, AFailedRefreshIsAnErrorTheLineShows) {
  EXPECT_EQ(FailedRefresh(0), BC_SYNC_TROUBLE_OFFLINE);
  EXPECT_EQ(FailedRefresh(401), BC_SYNC_TROUBLE_SERVER);
  EXPECT_EQ(FailedRefresh(403), BC_SYNC_TROUBLE_SERVER);
  EXPECT_EQ(FailedRefresh(500), BC_SYNC_TROUBLE_SERVER);
  Cycles cycles;
  for (int i = 0; i < 3; ++i) {
    End(cycles, FailedRefresh(401), kStart + base::Seconds(i * 4));
  }
  EXPECT_EQ(Shown(cycles).trouble, BC_SYNC_TROUBLE_SERVER);
  EXPECT_EQ(Shown(cycles).since, kStart.InMillisecondsFSinceUnixEpoch());
}

TEST(SyncTroubleTest, ACycleTheMacSleptThroughStartsTheRunAgain) {
  Cycles cycles;
  End(cycles, BC_SYNC_TROUBLE_OFFLINE, kStart);
  const base::Time slept = kStart + base::Seconds(30);
  const base::Time woke = slept + base::Hours(8);
  EXPECT_FALSE(cycles.Ended(BC_SYNC_TROUBLE_OFFLINE, Refused(), slept, woke));
  EXPECT_EQ(Shown(cycles).trouble, BC_SYNC_TROUBLE_NONE);
  EXPECT_FALSE(End(cycles, BC_SYNC_TROUBLE_OFFLINE, woke + base::Seconds(1)));
  EXPECT_TRUE(End(cycles, BC_SYNC_TROUBLE_OFFLINE, woke + base::Seconds(3)));
  EXPECT_EQ(Shown(cycles).since, woke.InMillisecondsFSinceUnixEpoch());
}

class Dice {
 public:
  explicit Dice(uint64_t seed) : seed_(seed) {}

  uint64_t Next() {
    uint64_t z = (seed_ += 0x9e3779b97f4a7c15u);
    z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9u;
    z = (z ^ (z >> 27)) * 0x94d049bb133111ebu;
    return z ^ (z >> 31);
  }

  size_t Below(size_t n) { return n ? static_cast<size_t>(Next() % n) : 0; }

 private:
  uint64_t seed_;
};

struct Step {
  int trouble;
  int refused;
  base::TimeDelta wait;
  base::TimeDelta takes;
};

bool SameShown(const bc_sync_activity& a, const bc_sync_activity& b) {
  return a.trouble == b.trouble && a.since == b.since && a.refused == b.refused &&
         a.refused_kind == b.refused_kind;
}

class Watched {
 public:
  std::string Take(const Step& step) {
    const Refused refused = step.refused == 0   ? Refused()
                            : step.refused == 1 ? Of(BC_SYNC_KIND_SPACES, 1)
                                                : Of(BC_SYNC_KIND_BOOKMARKS, step.refused);
    const base::Time started = ended_ + step.wait;
    const base::Time ended = started + step.takes;
    const bc_sync_activity was = Shown(cycles_);
    const bool changed = cycles_.Ended(step.trouble, refused, started, ended);
    const bc_sync_activity now = Shown(cycles_);
    if (changed != !SameShown(was, now)) {
      return "said changed " + std::to_string(changed) + " when it was not so";
    }
    if (step.trouble == BC_SYNC_TROUBLE_NONE || step.trouble == BC_SYNC_TROUBLE_THROTTLED) {
      run_.clear();
      ended_ = ended;
      if (now.trouble != step.trouble || now.since != 0 || now.refused != 0) {
        return "a cycle that went through left trouble shown";
      }
      return std::string();
    }
    if (!run_.empty() && (started - run_.back() > syncer::kMaxBackoffTime ||
                          ended - started > syncer::kMaxBackoffTime)) {
      run_.clear();
    }
    run_.push_back(ended);
    ended_ = ended;
    const bool lasting = run_.size() >= 3 || ended - run_.front() >= base::Minutes(2);
    if (!lasting) {
      return SameShown(was, now) ? std::string() : "a passing failure changed what is shown";
    }
    if (now.trouble != step.trouble ||
        now.since != run_.front().InMillisecondsFSinceUnixEpoch()) {
      return "a lasting failure shows " + std::to_string(now.trouble) + " since " +
             base::NumberToString(now.since);
    }
    const bool refusal = step.trouble == BC_SYNC_TROUBLE_REFUSED;
    if (now.refused != (refusal ? refused.count() : 0) ||
        now.refused_kind != (refusal ? refused.kind() : 0)) {
      return "a lasting failure shows the wrong refusals";
    }
    return std::string();
  }

 private:
  Cycles cycles_;
  std::vector<base::Time> run_;
  base::Time ended_ = kStart;
};

const int kTroubles[] = {BC_SYNC_TROUBLE_NONE,    BC_SYNC_TROUBLE_OFFLINE,
                         BC_SYNC_TROUBLE_SIGN_IN, BC_SYNC_TROUBLE_SERVER,
                         BC_SYNC_TROUBLE_THROTTLED, BC_SYNC_TROUBLE_REFUSED};

std::vector<base::TimeDelta> Waits() {
  return {base::TimeDelta(),         base::Seconds(30),   base::Seconds(119),
          syncer::kMaxBackoffTime,   syncer::kMaxBackoffTime + base::Seconds(1),
          base::Hours(8),            -base::Hours(1)};
}

std::vector<base::TimeDelta> Takes() {
  return {base::TimeDelta(), base::Seconds(2), syncer::kMaxBackoffTime,
          syncer::kMaxBackoffTime + base::Seconds(1), base::Hours(8), -base::Minutes(5)};
}

std::vector<Step> Alphabet(const std::vector<base::TimeDelta>& waits,
                           const std::vector<base::TimeDelta>& takes) {
  std::vector<Step> steps;
  for (int trouble : kTroubles) {
    for (base::TimeDelta wait : waits) {
      for (base::TimeDelta took : takes) {
        for (int refused : {0, 2}) {
          if (refused && trouble != BC_SYNC_TROUBLE_REFUSED) {
            continue;
          }
          steps.push_back({trouble, refused, wait, took});
        }
      }
    }
  }
  return steps;
}

size_t Explore(const Watched& from,
               const std::vector<Step>& alphabet,
               int depth,
               std::string* broken) {
  if (depth == 0 || !broken->empty()) {
    return 0;
  }
  size_t taken = 0;
  for (size_t i = 0; i < alphabet.size() && broken->empty(); ++i) {
    Watched next = from;
    const std::string wrong = next.Take(alphabet[i]);
    ++taken;
    if (!wrong.empty()) {
      *broken = wrong + " at step " + std::to_string(i) + " depth " + std::to_string(depth);
      return taken;
    }
    taken += Explore(next, alphabet, depth - 1, broken);
  }
  return taken;
}

TEST(SyncTroubleTest, EveryRunOfThreeCyclesShowsOnlyALastingTrouble) {
  const std::vector<Step> alphabet = Alphabet(
      {base::TimeDelta(), base::Seconds(119), syncer::kMaxBackoffTime + base::Seconds(1),
       -base::Hours(1)},
      {base::TimeDelta(), syncer::kMaxBackoffTime + base::Seconds(1), -base::Minutes(5)});
  std::string broken;
  const size_t taken = Explore(Watched(), alphabet, 3, &broken);
  EXPECT_EQ(broken, "");
  const size_t n = alphabet.size();
  EXPECT_EQ(n, 84u);
  EXPECT_EQ(taken, n + n * n + n * n * n);
}

TEST(SyncTroubleTest, LongRunsOfCyclesShowOnlyALastingTrouble) {
  const std::vector<Step> alphabet = Alphabet(Waits(), Takes());
  for (int seed = 0; seed < 4000; ++seed) {
    Dice dice(seed);
    Watched watched;
    for (int step = 0; step < 60; ++step) {
      const std::string wrong = watched.Take(alphabet[dice.Below(alphabet.size())]);
      ASSERT_EQ(wrong, "") << "seed " << seed << " step " << step;
    }
  }
}

TEST(SyncTroubleTest, TimesAtTheEdgesOfTheClockShowNothingFromOneFailure) {
  const base::Time edges[] = {base::Time(), base::Time::Min(), base::Time::Max(), kStart,
                              base::Time::UnixEpoch()};
  for (base::Time started : edges) {
    for (base::Time ended : edges) {
      for (int trouble : kTroubles) {
        Cycles cycles;
        cycles.Ended(trouble, Refused(), started, ended);
        const bc_sync_activity shown = Shown(cycles);
        const bool went_through =
            trouble == BC_SYNC_TROUBLE_NONE || trouble == BC_SYNC_TROUBLE_THROTTLED;
        EXPECT_EQ(shown.trouble, went_through ? trouble : BC_SYNC_TROUBLE_NONE);
        EXPECT_EQ(shown.since, 0);
      }
    }
  }
}

TEST(SyncTroubleTest, ARefusalIsOfOneKindOnlyWhenEveryOneWas) {
  const int kinds[] = {BC_SYNC_KIND_OTHER, BC_SYNC_KIND_SPACES, BC_SYNC_KIND_BOOKMARKS,
                       BC_SYNC_KIND_PASSWORDS};
  size_t tried = 0;
  for (int length = 0; length <= 5; ++length) {
    int count = 1;
    for (int i = 0; i < length; ++i) {
      count *= 4;
    }
    for (int each = 0; each < count; ++each) {
      Refused refused;
      int code = each;
      std::set<int> seen;
      for (int i = 0; i < length; ++i) {
        refused.Add(kinds[code % 4]);
        seen.insert(kinds[code % 4]);
        code /= 4;
      }
      ++tried;
      EXPECT_EQ(refused.count(), length);
      EXPECT_EQ(refused.kind(), seen.size() == 1 ? *seen.begin() : BC_SYNC_KIND_OTHER);
    }
  }
  EXPECT_EQ(tried, 1365u);
}

std::vector<SyncerError> Errors() {
  std::vector<SyncerError> errors = {SyncerError::Success(),
                                     SyncerError::ProtocolViolationError()};
  for (int code : {-1, -2, -6, -21, -100, -101, -105, -106, -118, -130, -324, -501}) {
    errors.push_back(SyncerError::NetworkError(code));
  }
  for (int status = 100; status < 600; status += 7) {
    errors.push_back(SyncerError::HttpError(static_cast<net::HttpStatusCode>(status)));
  }
  errors.push_back(SyncerError::HttpError(net::HTTP_UNAUTHORIZED));
  errors.push_back(SyncerError::HttpError(net::HTTP_FORBIDDEN));
  for (int type = syncer::SYNC_SUCCESS; type <= syncer::INVALID_MESSAGE; ++type) {
    errors.push_back(SyncerError::ProtocolError(static_cast<syncer::SyncProtocolErrorType>(type)));
  }
  return errors;
}

TEST(SyncTroubleTest, EveryPairOfErrorsIsTheDownloadsTroubleElseTheCommits) {
  const std::vector<SyncerError> errors = Errors();
  const Refused refused_ones[] = {Refused(), Of(BC_SYNC_KIND_SPACES, 1),
                                  Of(BC_SYNC_KIND_PASSWORDS, 4)};
  const SyncerError ok = SyncerError::Success();
  const std::set<int> troubles = {BC_SYNC_TROUBLE_NONE,    BC_SYNC_TROUBLE_OFFLINE,
                                  BC_SYNC_TROUBLE_SIGN_IN, BC_SYNC_TROUBLE_SERVER,
                                  BC_SYNC_TROUBLE_THROTTLED, BC_SYNC_TROUBLE_REFUSED};
  for (const Refused& refused : refused_ones) {
    for (const SyncerError& download : errors) {
      const int alone = Classify(download, ok, refused);
      EXPECT_TRUE(troubles.contains(alone)) << download.ToString();
      EXPECT_EQ(alone, Classify(ok, download, refused)) << download.ToString();
      const bool unauthorized = download.type() == SyncerError::Type::kHttpError &&
                                download.GetHttpErrorOrDie() == net::HTTP_UNAUTHORIZED;
      EXPECT_EQ(alone == BC_SYNC_TROUBLE_SIGN_IN, unauthorized) << download.ToString();
      const bool offline = download.type() == SyncerError::Type::kNetworkError;
      EXPECT_EQ(alone == BC_SYNC_TROUBLE_OFFLINE, offline) << download.ToString();
      if (alone == BC_SYNC_TROUBLE_REFUSED) {
        EXPECT_GT(refused.count(), 0);
      }
      for (const SyncerError& commit : errors) {
        const int both = Classify(download, commit, refused);
        EXPECT_EQ(both, alone != BC_SYNC_TROUBLE_NONE ? alone : Classify(commit, ok, refused))
            << download.ToString() << " " << commit.ToString();
      }
    }
  }
}

TEST(SyncTroubleTest, OnlyARefreshThatNeverReachedTheServerIsOffline) {
  for (int status = -2000; status <= 2000; ++status) {
    EXPECT_EQ(FailedRefresh(status), status == 0 ? BC_SYNC_TROUBLE_OFFLINE : BC_SYNC_TROUBLE_SERVER);
  }
  EXPECT_EQ(FailedRefresh(std::numeric_limits<int>::min()), BC_SYNC_TROUBLE_SERVER);
  EXPECT_EQ(FailedRefresh(std::numeric_limits<int>::max()), BC_SYNC_TROUBLE_SERVER);
}

TEST(SyncTroubleTest, ANameThatIsNotASettingIsAnotherKind) {
  for (std::string_view field : std::initializer_list<std::string_view>{
           "", "ilo_spaces", "Ilo_space", "ILO_SPACE", "bookmarks", "Bookmark", "passwords",
        "password ", " password", "sessions", "ilo_settings", "preferences", "extensions",
        "app", "theme", "typed_url", "history", "device_info", "nigori",
        std::string_view("bookmark\0", 9), "\xff\xfe"}) {
    EXPECT_EQ(KindOfField(field), BC_SYNC_KIND_OTHER) << field;
  }
}

TEST(SyncTroubleTest, AnyDownloadAnswersAtMostSpacesAndDevices) {
  const syncer::DataTypeSet ours = {syncer::ILO_SPACE, syncer::DEVICE_INFO};
  const std::string ids[] = {
      base::NumberToString(syncer::GetSpecificsFieldNumberFromDataType(syncer::ILO_SPACE)),
      base::NumberToString(syncer::GetSpecificsFieldNumberFromDataType(syncer::DEVICE_INFO)),
      base::NumberToString(syncer::GetSpecificsFieldNumberFromDataType(syncer::BOOKMARKS)),
      "", "0", "-1", "99999999999999999999"};
  for (int seed = 0; seed < 3000; ++seed) {
    Dice dice(seed);
    base::ListValue markers;
    syncer::DataTypeSet expected;
    for (size_t count = dice.Below(6); count > 0; --count) {
      switch (dice.Below(5)) {
        case 0: {
          const std::string& id = ids[dice.Below(std::size(ids))];
          if (id == ids[0]) {
            expected.Put(syncer::ILO_SPACE);
          } else if (id == ids[1]) {
            expected.Put(syncer::DEVICE_INFO);
          }
          markers.Append(base::DictValue().Set("data_type_id", id));
          break;
        }
        case 1:
          markers.Append(base::DictValue().Set("data_type_id", static_cast<int>(dice.Below(100))));
          break;
        case 2:
          markers.Append(base::Value(ids[dice.Below(std::size(ids))]));
          break;
        case 3:
          markers.Append(base::DictValue());
          break;
        case 4:
          markers.Append(base::ListValue());
          break;
      }
    }
    base::DictValue response;
    switch (dice.Below(4)) {
      case 0:
        response.SetByDottedPath("proto.get_updates.new_progress_marker", std::move(markers));
        break;
      case 1:
        response.SetByDottedPath("proto.get_updates.new_progress_marker", "markers");
        expected = syncer::DataTypeSet();
        break;
      case 2:
        response.Set("proto", "get_updates");
        expected = syncer::DataTypeSet();
        break;
      case 3:
        expected = syncer::DataTypeSet();
        break;
    }
    const syncer::DataTypeSet answered = Answered(response);
    EXPECT_TRUE(ours.HasAll(answered)) << "seed " << seed;
    EXPECT_EQ(answered, expected) << "seed " << seed;
  }
}

}
}
