#ifndef BROWSER_CORE_HANDED_H_
#define BROWSER_CORE_HANDED_H_

#include <cstddef>
#include <map>
#include <optional>
#include <vector>

#include "browser_core/handed_back.h"
#include "browser_core/handed_history.h"
#include "browser_core/public/browser_core.h"
#include "browser_core/space.h"
#include "content/public/browser/weak_document_ptr.h"
#include "url/origin.h"

namespace browser_core::handed {

struct Mark {
  bc_id home = 0;
  Space::Node node;
  std::vector<bc_id> split;
  std::optional<handed_back::Pin> pin;
  bc_id today_folder = 0;
  bc_id tile = 0;
  url::Origin given_on;
  bool users_press = false;
  bool camera = false;
  bool microphone = false;
  content::WeakDocumentPtr call_in;
};

Mark Leaving(const Space& from, bc_id tab);

void Given(bc_id tab, Mark left);

void TakenOver(bc_id tab);

void PassedOn(bc_id tab);

bool KeepsATile(bc_id tab);

const Mark* Of(bc_id tab);

const std::map<bc_id, Mark>& All();

void Left(bc_id tab);

bool Return(bc_id tab, bool follows = true);

void UsersAgain(bc_id tab);

void BindHistory(bc_id tab);

void BoundHistory(bc_id tab);

bool HistoryBound(bc_id tab);

bool MayGoTo(bc_id tab, int entry, bool from_page);

bool AgentMayGoTo(bc_id tab, int entry);

bool MayStep(bc_id tab, int offset);

handed_back::Today TodayWith(const Space& home);

handed_back::Pinned PinnedWith(const Space& home);

bool PlaceOf(bc_id tab, bc_handed_place* place);

bc_id OnTile(bc_id tile);

}

#endif
