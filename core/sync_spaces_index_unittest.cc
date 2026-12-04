#include "browser_core/sync_spaces_index.h"

#include <algorithm>
#include <cstdint>
#include <iterator>
#include <string>
#include <vector>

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

class SeededDice {
 public:
  explicit SeededDice(uint64_t seed) : state_(seed) {}

  size_t Below(size_t end) { return end ? static_cast<size_t>(Next() % end) : 0; }

 private:
  uint64_t Next() {
    uint64_t mixed = state_ += 0x9e3779b97f4a7c15u;
    mixed = (mixed ^ (mixed >> 30)) * 0xbf58476d1ce4e5b9u;
    mixed = (mixed ^ (mixed >> 27)) * 0x94d049bb133111ebu;
    return mixed ^ (mixed >> 31);
  }

  uint64_t state_;
};

TEST_F(SyncSpacesIndexTest, AnyRunOfPlacedChangesKeepsTheIndexAFreshOneWouldBe) {
  constexpr int kRuns = 200;
  constexpr int kSteps = 40;
  bc_id next_tab = 2'000'000'000;
  for (int seed = 0; seed < kRuns; ++seed) {
    SeededDice dice(seed);
    const auto below = [&](size_t end) { return dice.Below(end); };
    const auto chance = [&] { return dice.Below(2) == 0; };
    Space* space = Space::Create("Random");
    const auto entity = [&](Entity::Kind kind, const std::string& node) {
      Entity made;
      const bool today = kind == Entity::TODAY || kind == Entity::TODAY_FOLDER;
      made.set_id(today ? std::string(kTodayPrefix) + node : node);
      made.set_kind(kind);
      made.set_space(Key(space->node().id));
      return made;
    };
    const auto key_of = [&](bc_id row) { return Key(space->NodeOf(row)->id); };
    const auto named = [&](bc_id row, const base::Uuid& node) {
      space->RestoreNodes(space->node(), {{row, {node, space->NodeOf(row)->position}}});
      return Local{space, row};
    };
    Locals index = Index();
    for (int step = 0; step < kSteps; ++step) {
      std::vector<bc_id> tabs = space->pinned();
      std::ranges::copy(space->today(), std::back_inserter(tabs));
      std::vector<bc_id> folders;
      std::ranges::copy_if(space->pinned_rows(), std::back_inserter(folders),
                           [&](bc_id row) { return space->IsFolder(row); });
      std::ranges::copy(space->TodayFolders(), std::back_inserter(folders));
      const auto any_tab = [&] { return tabs.empty() ? bc_id{0} : tabs[below(tabs.size())]; };
      const auto any_folder = [&] {
        return folders.empty() || below(3) == 0 ? bc_id{0} : folders[below(folders.size())];
      };
      const bc_id tab = any_tab();
      const bc_id other = any_tab();
      const bc_id folder = any_folder();
      const bc_id to = any_folder();
      const size_t at = below(tabs.size() + 2);
      const bool yes = chance();
      const base::Uuid node = base::Uuid::GenerateRandomV4();
      const bc_id added = next_tab++;
      switch (below(10)) {
        case 0:
          Place(index, entity(Entity::TODAY, Key(node)), [&] {
            space->AddAt(added, at);
            return named(added, node);
          });
          break;
        case 1:
          Place(index, entity(Entity::PIN, Key(node)), [&] {
            space->AddPinned(added, folder, at, Url(added));
            return named(added, node);
          });
          break;
        case 2:
          Place(index, entity(Entity::FOLDER, Key(node)),
                [&] { return named(space->AddFolder("Folder", folder, at), node); });
          break;
        case 3:
          if (tab) {
            Place(index, entity(yes ? Entity::PIN : Entity::TODAY, key_of(tab)), [&] {
              space->Move(tab, yes, folder, at, &Url);
              return Local{space, tab};
            });
          }
          break;
        case 4:
          if (tab) {
            Place(index, entity(yes ? Entity::PIN : Entity::TODAY, key_of(tab)), [&] {
              if (yes) {
                space->Pin(tab, &Url);
              } else {
                space->Unpin(tab);
              }
              return Local{space, tab};
            });
          }
          break;
        case 5:
          if (folder) {
            Place(index, entity(yes ? Entity::FOLDER : Entity::TODAY_FOLDER, key_of(folder)),
                  [&] {
                    space->MoveFolder(folder, yes, to, at, &Url);
                    return yes ? Local{space, folder} : Local();
                  });
          }
          break;
        case 6:
          if (space->AddTodayFolder("Today", {tab, other})) {
            index = Index();
          }
          break;
        case 7:
          space->Split(tab, other, Url(tab), yes);
          index = Index();
          break;
        case 8:
          space->Remove(tab);
          index = Index();
          break;
        case 9:
          space->DeleteFolder(folder);
          index = Index();
          break;
      }
      ASSERT_EQ(index, Index()) << "seed " << seed << " step " << step;
    }
    Space::Delete(space->id());
    task_environment_.RunUntilIdle();
  }
}

}
}
