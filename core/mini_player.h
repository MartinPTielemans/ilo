#ifndef BROWSER_CORE_MINI_PLAYER_H_
#define BROWSER_CORE_MINI_PLAYER_H_

class PrefRegistrySimple;

namespace browser_core {

class Window;

void SetUpMiniPlayer();

void WatchFloatingPages();

void RegisterMiniPlayerPrefs(PrefRegistrySimple* registry);

bool MiniPlayerHasKeyboard();

int MiniPlayerShows();

void CameBackTo(Window& window);

}

#endif
