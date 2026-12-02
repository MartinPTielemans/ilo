#include "browser_core/sync_shown.h"

#include <map>
#include <string>
#include <vector>

#include "base/test/bind.h"
#include "base/test/task_environment.h"
#include "base/uuid.h"
#include "browser_core/sync_spaces_index.h"
#include "browser_core/sync_today_folders.h"
#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core::sync_spaces {
namespace {

using Entity = sync_spaces_pb::SpaceEntity;

constexpr char kHere[] = "laptop-guid";
constexpr char kBefore[] = "laptop-guid-before-sign-out";
constexpr char kDesk[] = "desk-guid";
constexpr char kTab[] = "4e5f6a7b-8c9d-4e0f-9a2b-3c4d5e6f7a8b";
constexpr char kOther[] = "5f6a7b8c-9d0e-4f1a-8b3c-4d5e6f7a8b9c";

bool Laptop(const std::string& device) {
  return device == kHere || device == kBefore;
}

bool Here(const std::string& device) {
  return device == kHere;
}

bool Kept(const std::string&) {
  return false;
}

bool Forgotten(const std::string& device) {
  return device == kDesk;
}

TEST(SyncShown, AComputersListIsNoNodeOfTheSpaces) {
  const std::string key = ShownKey(kDesk);
  EXPECT_TRUE(IsShownKey(key));
  EXPECT_EQ(DeviceOf(key), kDesk);
  EXPECT_FALSE(base::Uuid::ParseLowercase(NodeKey(key)).is_valid());
  EXPECT_FALSE(IsShownKey(kTab));
  EXPECT_FALSE(IsShownKey(std::string(kTodayPrefix) + kTab));
  EXPECT_FALSE(IsShownKey(kShownPrefix));
}

TEST(SyncShown, AListSaysWhichTodayTabsAndWhen) {
  const base::Time now = base::Time::FromTimeT(1'800'000'000);
  const Entity list = ShownList(kHere, {kOther, kTab, kOther}, now);
  EXPECT_EQ(list.id(), ShownKey(kHere));
  EXPECT_EQ(list.seen(), 1'800'000'000);
  ASSERT_EQ(list.shown_size(), 2);
  EXPECT_EQ(list.shown(0), kTab);
  EXPECT_EQ(list.shown(1), kOther);
}

TEST(SyncShown, AListFromAComputerAheadOfTimeSaysNow) {
  const base::Time now = base::Time::FromTimeT(1'800'000'000);
  EXPECT_EQ(Received(ShownList(kDesk, {kTab}, now + base::Days(400)), now).seen(),
            now.ToTimeT());
  EXPECT_EQ(Received(ShownList(kDesk, {kTab}, now - base::Hours(1)), now).seen(),
            (now - base::Hours(1)).ToTimeT());
}

TEST(SyncShown, AComputerWritesItsListWhenItChanges) {
  const base::Time now = base::Time::FromTimeT(1'800'000'000);
  ShownLists lists;
  ShownWrite first = WriteShown(lists, kHere, &Here, &Kept, {kTab}, false, now);
  ASSERT_TRUE(first.put);
  EXPECT_TRUE(first.deleted.empty());
  lists[first.put->id()] = *first.put;

  EXPECT_TRUE(WriteShown(lists, kHere, &Here, &Kept, {kTab}, true, now + base::Hours(23)).empty());
  const ShownWrite more = WriteShown(lists, kHere, &Here, &Kept, {kTab, kOther}, false, now);
  ASSERT_TRUE(more.put);
  EXPECT_EQ(more.put->shown_size(), 2);

  const ShownWrite none = WriteShown(lists, kHere, &Here, &Kept, {}, false, now);
  EXPECT_FALSE(none.put);
  EXPECT_EQ(none.deleted, std::vector<std::string>{ShownKey(kHere)});
  EXPECT_TRUE(WriteShown({}, kHere, &Here, &Kept, {}, false, now).empty());
  EXPECT_TRUE(WriteShown({}, "", &Here, &Kept, {kTab}, true, now).empty());
}

TEST(SyncShown, AnUntouchedComputerLetsItsListAge) {
  const base::Time now = base::Time::FromTimeT(1'800'000'000);
  ShownLists lists;
  lists[ShownKey(kHere)] = ShownList(kHere, {kTab}, now - base::Days(20));
  EXPECT_TRUE(WriteShown(lists, kHere, &Here, &Kept, {kTab}, false, now).empty());
  const ShownWrite used = WriteShown(lists, kHere, &Here, &Kept, {kTab}, true, now);
  ASSERT_TRUE(used.put);
  EXPECT_EQ(used.put->seen(), now.ToTimeT());
}

TEST(SyncShown, AListThatChangesWhileNobodyUsesTheComputerKeepsItsTime) {
  const base::Time now = base::Time::FromTimeT(1'800'000'000);
  ShownLists lists;
  lists[ShownKey(kHere)] = ShownList(kHere, {kTab, kOther}, now - base::Days(20));
  const ShownWrite closed = WriteShown(lists, kHere, &Here, &Kept, {kTab}, false, now);
  ASSERT_TRUE(closed.put);
  EXPECT_EQ(closed.put->shown_size(), 1);
  EXPECT_EQ(closed.put->seen(), (now - base::Days(20)).ToTimeT());
  const ShownWrite switched = WriteShown(lists, kHere, &Here, &Kept, {kTab}, true, now);
  ASSERT_TRUE(switched.put);
  EXPECT_EQ(switched.put->seen(), now.ToTimeT());
}

TEST(SyncShown, AComputerTakesBackItsListsFromBeforeASignOutAndNoOtherComputers) {
  const base::Time now = base::Time::FromTimeT(1'800'000'000);
  ShownLists lists;
  lists[ShownKey(kBefore)] = ShownList(kBefore, {kTab}, now - base::Days(2));
  lists[ShownKey(kDesk)] = ShownList(kDesk, {kTab}, now - base::Days(2));
  const ShownWrite write = WriteShown(lists, kHere, &Laptop, &Kept, {kOther}, false, now);
  EXPECT_EQ(write.deleted, std::vector<std::string>{ShownKey(kBefore)});
  ASSERT_TRUE(write.put);
  EXPECT_EQ(write.put->id(), ShownKey(kHere));

  lists[ShownKey(kHere)] = *write.put;
  EXPECT_EQ(ShownByUs(lists, &Laptop),
            (std::vector<std::string>{ShownKey(kHere), ShownKey(kBefore)}));
}

TEST(SyncShown, AGoneComputersListIsForgottenAfterSixtyDays) {
  const base::Time now = base::Time::FromTimeT(1'800'000'000);
  ShownLists lists;
  lists[ShownKey(kHere)] = ShownList(kHere, {kTab}, now);
  lists[ShownKey(kDesk)] = ShownList(kDesk, {kTab}, now - base::Days(59));
  EXPECT_TRUE(WriteShown(lists, kHere, &Here, &Forgotten, {kTab}, false, now).empty());
  EXPECT_TRUE(WriteShown(lists, kHere, &Here, &Kept, {kTab}, false, now + base::Days(2)).empty());
  EXPECT_EQ(WriteShown(lists, kHere, &Here, &Forgotten, {kTab}, false, now + base::Days(1)).deleted,
            std::vector<std::string>{ShownKey(kDesk)});
}

TEST(SyncShown, AComputerIsGoneOnlyOnceTheDevicesHeardAfterItsListCameLeaveItOut) {
  const base::Time arrived = base::Time::FromTimeT(1'800'000'000);
  EXPECT_FALSE(Gone(arrived, std::nullopt, false));
  EXPECT_FALSE(Gone(arrived, arrived - base::Seconds(1), false));
  EXPECT_FALSE(Gone(arrived, arrived, false));
  EXPECT_TRUE(Gone(arrived, arrived + base::Seconds(1), false));
  EXPECT_FALSE(Gone(arrived, arrived + base::Seconds(1), true));
}

TEST(SyncShown, ATabShownByTwoComputersIsHeldByTheLatestList) {
  const base::Time now = base::Time::FromTimeT(1'800'000'000);
  ShownLists lists;
  lists[ShownKey(kDesk)] = ShownList(kDesk, {kTab}, now - base::Days(3));
  lists[ShownKey("studio-guid")] = ShownList("studio-guid", {kTab, kOther}, now - base::Hours(2));
  lists[ShownKey(kHere)] = ShownList(kHere, {kOther}, now);
  const std::map<std::string, base::Time> shown =
      ShownElsewhere(lists, [](const std::string& device) { return !Laptop(device); });
  ASSERT_EQ(shown.size(), 2u);
  EXPECT_EQ(shown.at(kTab), now - base::Hours(2));
  EXPECT_EQ(shown.at(kOther), now - base::Hours(2));
}

TEST(SyncShown, OnlyAnotherComputersListHoldsATab) {
  const base::Time now = base::Time::FromTimeT(1'800'000'000);
  ShownLists lists;
  lists[ShownKey(kBefore)] = ShownList(kBefore, {kTab}, now);
  lists[ShownKey(kDesk)] = ShownList(kDesk, {kOther}, now);
  const std::map<std::string, base::Time> shown =
      ShownElsewhere(lists, [](const std::string& device) { return !Laptop(device); });
  EXPECT_TRUE(shown.contains(kOther));
  EXPECT_FALSE(shown.contains(kTab));
  EXPECT_TRUE(ShownElsewhere(lists, &Kept).empty());
}

class HearingTest : public testing::Test {
 protected:
  base::test::TaskEnvironment task_environment_{
      base::test::TaskEnvironment::TimeSource::MOCK_TIME};
  int heard_ = 0;
  Hearing hearing_{base::BindLambdaForTesting([this] { ++heard_; })};
};

TEST_F(HearingTest, AComputerBackWaitsForADownloadThatStartedAfterIt) {
  const base::Time before = base::Time::Now();
  task_environment_.FastForwardBy(base::Seconds(1));
  hearing_.Away();
  EXPECT_FALSE(hearing_.heard());
  hearing_.Downloaded(before);
  EXPECT_FALSE(hearing_.heard());
  task_environment_.FastForwardBy(base::Seconds(5));
  hearing_.Downloaded(base::Time::Now());
  EXPECT_TRUE(hearing_.heard());
  EXPECT_EQ(heard_, 1);
  task_environment_.FastForwardBy(kUnheardAtMost * 2);
  EXPECT_EQ(heard_, 1);
}

TEST_F(HearingTest, AComputerThatHearsNothingArchivesAfterTwoMinutes) {
  hearing_.Away();
  task_environment_.FastForwardBy(kUnheardAtMost - base::Seconds(1));
  EXPECT_FALSE(hearing_.heard());
  task_environment_.FastForwardBy(base::Seconds(1));
  EXPECT_TRUE(hearing_.heard());
  EXPECT_EQ(heard_, 1);
}

TEST_F(HearingTest, WakingOrReconnectingWaitsAgainWithAFreshFallback) {
  hearing_.Away();
  hearing_.Downloaded(base::Time::Now());
  ASSERT_TRUE(hearing_.heard());
  task_environment_.FastForwardBy(base::Minutes(30));
  const base::Time asleep = base::Time::Now();
  hearing_.Away();
  EXPECT_FALSE(hearing_.heard());
  hearing_.Downloaded(asleep - base::Minutes(1));
  EXPECT_FALSE(hearing_.heard());
  task_environment_.FastForwardBy(kUnheardAtMost - base::Seconds(1));
  EXPECT_FALSE(hearing_.heard());
  hearing_.Away();
  task_environment_.FastForwardBy(kUnheardAtMost - base::Seconds(1));
  EXPECT_FALSE(hearing_.heard());
  task_environment_.FastForwardBy(base::Seconds(1));
  EXPECT_TRUE(hearing_.heard());
  EXPECT_EQ(heard_, 2);
}

}
}
