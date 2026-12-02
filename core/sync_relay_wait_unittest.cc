#include "browser_core/sync_relay_wait.h"

#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core {
namespace {

const base::TimeTicks kStart = base::TimeTicks() + base::Hours(1);

base::TimeDelta Waited(RelayWait& wait) {
  base::TimeDelta waited;
  while (std::optional<base::TimeDelta> next = wait.Next()) {
    waited += *next;
  }
  return waited;
}

TEST(SyncRelayWaitTest, WaitsLongerEachTimeThenRests) {
  RelayWait wait;
  EXPECT_EQ(wait.Next(), base::Seconds(2));
  EXPECT_EQ(wait.Next(), base::Seconds(4));
  EXPECT_EQ(wait.Next(), base::Seconds(8));
  RelayWait fresh;
  EXPECT_LT(Waited(fresh), base::Minutes(15));
  EXPECT_EQ(fresh.Next(), std::nullopt);
  EXPECT_EQ(fresh.Next(), std::nullopt);
}

TEST(SyncRelayWaitTest, ARelayRefusedAsItOpensKeepsWaitingLonger) {
  RelayWait wait;
  for (int i = 0; i < 4; ++i) {
    wait.Next();
    wait.Opened(kStart + base::Seconds(i));
    wait.Closed(kStart + base::Seconds(i) + base::Milliseconds(50));
  }
  EXPECT_EQ(wait.Next(), base::Seconds(32));
}

TEST(SyncRelayWaitTest, ARelayThatStayedOpenStartsOverFromTheShortestWait) {
  RelayWait wait;
  wait.Next();
  wait.Next();
  wait.Opened(kStart);
  wait.Closed(kStart + kSteadyRelay);
  EXPECT_EQ(wait.Next(), base::Seconds(2));
}

TEST(SyncRelayWaitTest, ClosedWithoutOpeningDoesntStartOver) {
  RelayWait wait;
  wait.Next();
  wait.Next();
  wait.Closed(kStart + base::Hours(1));
  EXPECT_EQ(wait.Next(), base::Seconds(8));
}

TEST(SyncRelayWaitTest, ResetWakesARestingRelay) {
  RelayWait wait;
  Waited(wait);
  wait.Reset();
  EXPECT_EQ(wait.Next(), base::Seconds(2));
}

}
}
