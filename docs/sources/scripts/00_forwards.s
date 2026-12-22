module Forwards;

// This module serves only to contain forward declarations so that they don't need
// to be repeated in each script using them. Its file name begins with two zeros
// to ensure it gets loaded first, because the loading is done in alphabetical
// order of the file names.

int unit::WalkToPt(CMovableObj *pObj, TSL3DPoint* ppt, long nDist, long *plBefore);
int unit::Walk(CMovableObj *pObj, long x, long y, long z, long nDist, long *plBefore);
int unit::StepToPt(CUnit *pu, TSL3DPoint *ppt, long nDist, dword dwTime);
int unit::StepToXY(CUnit *pu, long x, long y, long nDist, dword dwTime);
int unit::MoveToPt(CUnit *pu, TSL3DPoint *ppt, long nDist);
int unit::MoveToXY(CUnit *pu, long x, long y, long nDist);
int unit::MoveToHandle(CUnit *pu, long h, long nDist);

long loafer::Wander(CUnit* self, long lRange);

long loafer::Loiter(CVillager* pVillager, long lPrev);
long loafer::VisitNeighbour(CUnit* pUnit);
long loafer::GoShopping(CUnit* pUnit);
long loafer::Converse(CUnit* pUnit);
//long loafer::HideFromDanger(CUnit* pUnit);

void villager::GetOutdoors(CUnit* self);
void villager::Enter(CUnit* self, CMapObj* pBuilding);
long villager::GoInBuilding(CUnit* self, long hBuilding, long lTime);
long villager::Load(CVillager* self, long hLoadSource, word wCargo, long lInTime);
long villager::Unload(CVillager* self, long hUnloadDest, long lInTime);

void r_refill_armies::RefillArmies(word wKingdom, long rid);