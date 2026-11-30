import µb from './background.js';

async function apply() {
    let managed = {};
    try {
        managed = await chrome.storage.managed.get([ 'ilo', 'toOverwrite' ]) || {};
    } catch {
    }
    const ilo = managed.ilo;
    if ( ilo instanceof Object === false ) { return; }
    const admin = managed.toOverwrite instanceof Object ? managed.toOverwrite : {};
    let changed = false;
    const adminLists = Array.isArray(admin.filterLists) && admin.filterLists.length !== 0;
    if ( Array.isArray(ilo.on) && Array.isArray(ilo.off) && adminLists === false ) {
        const before = new Set(µb.selectedFilterLists);
        const after = new Set(before);
        for ( const key of ilo.on ) { after.add(key); }
        for ( const key of ilo.off ) { after.delete(key); }
        if ( after.size !== before.size || [ ...after ].some(key => before.has(key) === false) ) {
            µb.applyFilterListSelection({ toSelect: [ ...after ] });
            changed = true;
        }
    }
    if ( typeof ilo.filters === 'string' && Array.isArray(admin.filters) === false ) {
        const kept = await µb.loadUserFilters();
        const content = kept instanceof Object && typeof kept.content === 'string'
            ? kept.content
            : '';
        if ( content.trim() !== ilo.filters.trim() ) {
            await µb.saveUserFilters(ilo.filters);
            changed = true;
        }
    }
    if ( changed ) {
        await µb.loadFilterLists();
    }
}

let applying = Promise.resolve();
function applySoon() {
    applying = applying.then(apply, apply);
}

export default function settingsFromIlo() {
    chrome.storage.onChanged.addListener((changes, area) => {
        if ( area === 'managed' && changes.ilo ) { applySoon(); }
    });
    applySoon();
}
