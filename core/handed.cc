#include "browser_core/handed.h"

#include <algorithm>
#include <utility>

#include "base/functional/bind.h"
#include "base/no_destructor.h"
#include "base/time/time.h"
#include "browser_core/agent_autofill.h"
#include "browser_core/agent_session.h"
#include "browser_core/favorites.h"
#include "browser_core/handed_place.h"
#include "browser_core/tab.h"
#include "browser_core/window.h"
#include "content/public/browser/history_traversal.h"
#include "content/public/browser/navigation_controller.h"
#include "content/public/browser/navigation_entry.h"
#include "content/public/browser/render_frame_host.h"
#include "content/public/browser/web_contents.h"

namespace browser_core::handed {

namespace {

std::map<bc_id, Mark>& Marks() {
  static base::NoDestructor<std::map<bc_id, Mark>> marks;
  return *marks;
}

handed_history::Bounds& Bounds() {
  static base::NoDestructor<handed_history::Bounds> bounds;
  return *bounds;
}

bool MayTraverse(bc_id tab, int index, bool from_page) {
  content::WebContents* contents = Tab::FromId(tab);
  content::NavigationEntry* entry =
      contents ? contents->GetController().GetEntryAtIndex(index) : nullptr;
  return !entry || MayGoTo(tab, entry->GetUniqueID(), from_page);
}

}

Mark Leaving(const Space& from, bc_id tab) {
  const Space::Node* node = from.NodeOf(tab);
  std::map<bc_id, std::vector<bc_id>> handed;
  for (const auto& [given, mark] : Marks()) {
    if (mark.home == from.id()) {
      handed[given] = mark.split;
    }
  }
  std::vector<bc_id> split = handed_back::SplitWith(from.Panes(tab), tab, handed);
  if (split.size() < 2) {
    split.clear();
  }
  return {.home = from.id(),
          .node = node ? *node : Space::Node(),
          .split = std::move(split),
          .pin = handed_back::PinOf(from, tab),
          .today_folder = handed_back::TodayFolderOf(from, tab)};
}

void Given(bc_id tab, Mark left) {
  if (content::WebContents* contents = Tab::FromId(tab)) {
    left.given_on = contents->GetPrimaryMainFrame()->GetLastCommittedOrigin();
  }
  Marks().insert_or_assign(tab, std::move(left));
  BindHistory(tab);
  PassedOn(tab);
}

void TakenOver(bc_id tab) {
  if (auto mark = Marks().find(tab); mark != Marks().end()) {
    mark->second.users_press = true;
  }
}

void PassedOn(bc_id tab) {
  auto mark = Marks().find(tab);
  if (mark == Marks().end()) {
    return;
  }
  Mark& kept = mark->second;
  kept.users_press = false;
  const Tab* page = Tab::Get(tab);
  content::WebContents* contents = Tab::FromId(tab);
  const bool on_given_origin =
      contents && contents->GetPrimaryMainFrame()->GetLastCommittedOrigin() == kept.given_on;
  const Tab::Captures uses = page && on_given_origin ? page->captures() : Tab::Captures();
  kept.camera = uses.camera;
  kept.microphone = uses.microphone;
  kept.call_in = on_given_origin ? contents->GetPrimaryMainFrame()->GetWeakDocumentPtr()
                                 : content::WeakDocumentPtr();
}

bool KeepsATile(bc_id tab) {
  const bool named =
      std::ranges::any_of(Marks(), [tab](const auto& each) { return each.second.tile == tab; });
  return handed_place::KeepsATile(named, named && Favorites::Has(tab));
}

const Mark* Of(bc_id tab) {
  auto it = Marks().find(tab);
  return it == Marks().end() ? nullptr : &it->second;
}

const std::map<bc_id, Mark>& All() {
  return Marks();
}

void Left(bc_id tab) {
  Marks().erase(tab);
  if (!Bounds().Free(tab)) {
    return;
  }
  if (content::WebContents* contents = Tab::FromId(tab)) {
    content::SetHistoryTraversalFilter(contents, {});
  }
}

bool Return(bc_id tab, bool follows) {
  const Mark* kept = Of(tab);
  Space* in = Space::Holding(tab);
  if (!kept || !in || !in->agent()) {
    return false;
  }
  const Mark mark = *kept;
  if (mark.tile &&
      handed_place::OnItsTile({.favorite = Favorites::Has(mark.tile),
                               .same_profile = Favorites::ProfileOf(mark.tile) == in->profile()}) &&
      Window::ReturnFavorite(tab, mark.tile)) {
    UsersAgain(tab);
    return true;
  }
  Space* home = Space::FromId(mark.home);
  if (!home || home->agent() || home->own() || home->profile() != in->profile()) {
    return false;
  }
  if (in->IsPinned(tab)) {
    in->Unpin(tab);
  }
  Window::MoveToSpace(tab, mark.home, false, follows);
  if (Space::Holding(tab) != home) {
    return false;
  }
  if (!mark.tile) {
    handed_back::Put(*home, tab, mark.node, mark.split, mark.pin, mark.today_folder);
  }
  if (!mark.split.empty()) {
    Window::PanesChanged();
  }
  UsersAgain(tab);
  return true;
}

void UsersAgain(bc_id tab) {
  if (Tab* back = Tab::Get(tab)) {
    back->set_last_seen(base::Time::Now());
  }
  FillForUser(tab);
}

void BindHistory(bc_id tab) {
  content::WebContents* contents = Tab::FromId(tab);
  if (!contents) {
    Bounds().Set(tab, {}, 0);
    return;
  }
  content::NavigationController& controller = contents->GetController();
  std::vector<int> entries;
  entries.reserve(controller.GetEntryCount());
  for (int i = 0; i < controller.GetEntryCount(); ++i) {
    entries.push_back(controller.GetEntryAtIndex(i)->GetUniqueID());
  }
  const content::NavigationEntry* on = controller.GetLastCommittedEntry();
  Bounds().Set(tab, entries, on ? on->GetUniqueID() : 0);
  content::SetHistoryTraversalFilter(contents, base::BindRepeating(&MayTraverse, tab));
}

void BoundHistory(bc_id tab) {
  if (Bounds().Has(tab) && Tab::FromId(tab)) {
    BindHistory(tab);
  }
}

bool HistoryBound(bc_id tab) {
  return Bounds().Has(tab);
}

bool MayGoTo(bc_id tab, int entry, bool from_page) {
  return Bounds().MayGoTo(tab, entry, IsHeld(tab), from_page);
}

bool AgentMayGoTo(bc_id tab, int entry) {
  return Bounds().MayGoTo(tab, entry, false, false);
}

bool MayStep(bc_id tab, int offset) {
  if (!HistoryBound(tab)) {
    return true;
  }
  content::WebContents* contents = Tab::FromId(tab);
  if (!contents) {
    return IsHeld(tab);
  }
  const content::NavigationEntry* entry = contents->GetController().GetEntryAtOffset(offset);
  return entry && MayGoTo(tab, entry->GetUniqueID(), false);
}

handed_back::Today TodayWith(const Space& home) {
  std::vector<handed_back::HeldToday> held;
  for (const auto& [tab, mark] : Marks()) {
    if (mark.home == home.id() && !mark.pin && !mark.tile) {
      held.push_back(
          {.tab = tab, .node = mark.node, .folder = mark.today_folder, .split = mark.split});
    }
  }
  return handed_back::TodayWith(home, held);
}

handed_back::Pinned PinnedWith(const Space& home) {
  std::vector<handed_back::Held> held;
  for (const auto& [tab, mark] : Marks()) {
    if (mark.home == home.id() && mark.pin) {
      held.push_back({.tab = tab, .node = mark.node, .pin = *mark.pin, .split = mark.split});
    }
  }
  return handed_back::PinnedWith(home, held);
}

bool PlaceOf(bc_id tab, bc_handed_place* place) {
  const Mark* mark = Of(tab);
  const Space* in = Space::Holding(tab);
  if (!mark || !in || !in->agent() || !place) {
    return false;
  }
  const bool same_profile = mark->tile && Favorites::ProfileOf(mark->tile) == in->profile();
  if (mark->tile && handed_place::OnItsTile({.favorite = Favorites::Has(mark->tile),
                                             .same_profile = same_profile})) {
    *place = {.tile = mark->tile};
    return true;
  }
  const Space* home = Space::FromId(mark->home);
  if (!home || home->agent() || home->own() || home->profile() != in->profile()) {
    return false;
  }
  if (mark->tile) {
    *place = {.home = home->id()};
    return true;
  }
  const std::optional<handed_back::Place> at = [&] {
    if (mark->pin) {
      const handed_back::Pinned pinned = PinnedWith(*home);
      return handed_back::PlaceOf(pinned.rows, pinned.folders, tab);
    }
    const handed_back::Today today = TodayWith(*home);
    return handed_back::PlaceOf(today.rows, today.folders, tab);
  }();
  if (!at) {
    return false;
  }
  *place = {.home = home->id(),
            .pinned = mark->pin.has_value(),
            .folder = at->folder,
            .index = at->index};
  return true;
}

bc_id OnTile(bc_id tile) {
  if (!KeepsATile(tile)) {
    return 0;
  }
  auto kept = std::ranges::find(Marks(), tile, [](const auto& each) { return each.second.tile; });
  return kept == Marks().end() ? 0 : kept->first;
}

}
