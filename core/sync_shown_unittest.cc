#include "browser_core/sync_shown.h"

#include <map>
#include <string>
#include <vector>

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

TEST(SyncShown, AComputerWritesItsListOnlyWhenItChangesOrAgesADay) {
  const base::Time now = base::Time::FromTimeT(1'800'000'000);
  ShownLists lists;
  ShownWrite first = WriteShown(lists, kHere, &Laptop, {kTab}, now);
  ASSERT_TRUE(first.put);
  EXPECT_TRUE(first.deleted.empty());
  lists[first.put->id()] = *first.put;

  EXPECT_TRUE(WriteShown(lists, kHere, &Laptop, {kTab}, now + base::Hours(23)).empty());
  EXPECT_TRUE(WriteShown(lists, kHere, &Laptop, {kTab}, now + base::Days(1)).put);
  const ShownWrite more = WriteShown(lists, kHere, &Laptop, {kTab, kOther}, now);
  ASSERT_TRUE(more.put);
  EXPECT_EQ(more.put->shown_size(), 2);

  const ShownWrite none = WriteShown(lists, kHere, &Laptop, {}, now);
  EXPECT_FALSE(none.put);
  EXPECT_EQ(none.deleted, std::vector<std::string>{ShownKey(kHere)});
  EXPECT_TRUE(WriteShown({}, kHere, &Laptop, {}, now).empty());
  EXPECT_TRUE(WriteShown({}, "", &Laptop, {kTab}, now).empty());
}

TEST(SyncShown, AComputerTakesBackItsListFromBeforeASignOutAndNoOtherComputers) {
  const base::Time now = base::Time::FromTimeT(1'800'000'000);
  ShownLists lists;
  lists[ShownKey(kBefore)] = ShownList(kBefore, {kTab}, now - base::Days(2));
  lists[ShownKey(kDesk)] = ShownList(kDesk, {kTab}, now - base::Days(2));
  const ShownWrite write = WriteShown(lists, kHere, &Laptop, {kOther}, now);
  EXPECT_EQ(write.deleted, std::vector<std::string>{ShownKey(kBefore)});
  ASSERT_TRUE(write.put);
  EXPECT_EQ(write.put->id(), ShownKey(kHere));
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
  EXPECT_EQ(shown.at(kTab), base::Time::FromTimeT((now - base::Hours(2)).ToTimeT()));
  EXPECT_EQ(shown.at(kOther), base::Time::FromTimeT((now - base::Hours(2)).ToTimeT()));
}

TEST(SyncShown, OnlyAnotherComputersListHoldsATab) {
  const base::Time now = base::Time::FromTimeT(1'800'000'000);
  ShownLists lists;
  lists[ShownKey(kBefore)] = ShownList(kBefore, {kTab}, now);
  lists[ShownKey(kDesk)] = ShownList(kDesk, {kOther}, now);
  EXPECT_TRUE(
      ShownElsewhere(lists, [](const std::string& device) { return !Laptop(device); }).count(
          kOther));
  EXPECT_FALSE(
      ShownElsewhere(lists, [](const std::string& device) { return !Laptop(device); }).count(
          kTab));
  EXPECT_TRUE(ShownElsewhere(lists, [](const std::string&) { return false; }).empty());
}

}
}
