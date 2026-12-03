#include "browser_core/sync_spaces_index.h"

#include <string>

#include "base/test/task_environment.h"
#include "base/uuid.h"
#include "browser_core/space.h"
#include "browser_core/sync_shown.h"
#include "browser_core/sync_today_folders.h"
#include "testing/gtest/include/gtest/gtest.h"
#include "url/gurl.h"

namespace browser_core::sync_spaces {
namespace {

using Entity = sync_spaces_pb::SpaceEntity;

constexpr char kNode[] = "4e5f6a7b-8c9d-4e0f-9a2b-3c4d5e6f7a8b";

syncer::EntityData DataWith(const Entity& entity, const std::string& more = std::string()) {
  syncer::EntityData data;
  data.specifics.mutable_ilo_space()->set_entity(entity.SerializeAsString() + more);
  return data;
}

TEST(SyncSpacesEntities, AComputersShownListIsValidHereAndNoEntityToAShippedDesktop) {
  Entity tab;
  tab.set_id(std::string(kTodayPrefix) + kNode);
  tab.set_kind(Entity::TODAY);
  EXPECT_TRUE(Parse(DataWith(tab)).has_value());
  EXPECT_TRUE(Valid(DataWith(tab)));

  const Entity shown = ShownList("desk-guid", {kNode}, base::Time::FromTimeT(1'800'000'000));
  EXPECT_FALSE(Parse(DataWith(shown)).has_value());
  EXPECT_TRUE(ParseShown(DataWith(shown)).has_value());
  EXPECT_TRUE(Valid(DataWith(shown)));

  const std::string newer("\xc0\x3e\x01", 3);
  EXPECT_TRUE(Valid(DataWith(shown, newer)));
  EXPECT_FALSE(Parse(DataWith(shown, newer)).has_value());

  Entity odd;
  odd.set_id("desk-guid");
  EXPECT_FALSE(Valid(DataWith(odd)));
  EXPECT_FALSE(Valid(syncer::EntityData()));
}

class SyncSpacesIndexTest : public testing::Test {
 protected:
  void SetUp() override { work_ = Space::Create("Work"); }

  void TearDown() override {
    Space::Delete(work_->id());
    task_environment_.RunUntilIdle();
  }

  std::string KeyOf(bc_id row) const { return Key(work_->NodeOf(row)->id); }

  Entity Of(Entity::Kind kind, const std::string& node) const {
    Entity entity;
    const bool today = kind == Entity::TODAY || kind == Entity::TODAY_FOLDER;
    entity.set_id(today ? std::string(kTodayPrefix) + node : node);
    entity.set_kind(kind);
    entity.set_space(Key(work_->node().id));
    return entity;
  }

  static GURL Url(bc_id tab) { return GURL("https://example.com/" + std::to_string(tab)); }

  base::test::TaskEnvironment task_environment_;
  Space* work_ = nullptr;
};

TEST_F(SyncSpacesIndexTest, APinnedFolderThatBecomesTodaysTakesItsInnerFoldersOutOfTheIndex) {
  const bc_id trip = work_->AddFolder("Trip", 0, 0);
  work_->AddPinned(1, trip, 0, Url(1));
  const bc_id days = work_->AddFolder("Days", trip, 1);
  work_->AddPinned(2, days, 0, Url(2));
  Locals index = Index();
  const std::string inner = KeyOf(days);
  ASSERT_TRUE(index.contains(inner));

  Place(index, Of(Entity::TODAY_FOLDER, KeyOf(trip)), [&] {
    work_->MoveFolder(trip, false, 0, 0, &Url);
    return Local();
  });

  ASSERT_TRUE(work_->IsTodayFolder(trip));
  EXPECT_FALSE(index.contains(inner));
  EXPECT_EQ(index, Index());
}

TEST_F(SyncSpacesIndexTest, ATodayFolderEmptiedByItsLastTabLeavingIsOutOfTheIndex) {
  work_->AddAt(11, 0);
  work_->AddAt(12, 1);
  const bc_id trip = work_->AddTodayFolder("Trip", {11, 12});
  ASSERT_TRUE(trip);
  Locals index = Index();
  const std::string folder = KeyOf(trip);
  ASSERT_TRUE(index.contains(folder));

  for (const bc_id tab : {bc_id{11}, bc_id{12}}) {
    Place(index, Of(Entity::PIN, KeyOf(tab)), [&] {
      work_->Pin(tab, &Url);
      return Local{work_, tab};
    });
  }

  ASSERT_FALSE(work_->IsFolder(trip));
  EXPECT_FALSE(index.contains(folder));
  EXPECT_EQ(index, Index());
}

TEST_F(SyncSpacesIndexTest, ANewTodayTabIsInTheIndexWhereItWasPut) {
  work_->AddAt(11, 0);
  Locals index = Index();
  const base::Uuid node = base::Uuid::GenerateRandomV4();

  Place(index, Of(Entity::TODAY, Key(node)), [&] {
    work_->AddAt(12, 1);
    work_->RestoreNodes(work_->node(), {{12, {node, work_->NodeOf(12)->position}}});
    return Local{work_, 12};
  });

  EXPECT_EQ(index.at(Key(node)), (Local{work_, 12}));
  EXPECT_EQ(index, Index());
}

}
}
