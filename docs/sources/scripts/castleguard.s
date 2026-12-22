module castleguard;



void Guard(CUnit* pGuard, TSL3DPoint ptgGuard, TSL3DPoint ptgFacing, long lBefore)
{
  unit::WalkToPt((CMovableObj*)pGuard, &ptgGuard, 0, &lBefore);
  pGuard->FaceTo(&ptgFacing);
};



void Patrol(CUnit* pGuard, TSL3DPoint ptgPatrol1, TSL3DPoint ptgPatrol2, long lBefore)
{
  long res;
  res = unit::WalkToPt((CMovableObj*)pGuard, &ptgPatrol1, 0, &lBefore);
  if (res == MSR_NOPATH) pGuard->Breath(this, 1000, &lBefore);
  while (TRUE)
  {
    res = unit::WalkToPt((CMovableObj*)pGuard, &ptgPatrol1, 0, &lBefore);
    if (res == MSR_NOPATH) pGuard->Breath(this, 1000, &lBefore);
    res = unit::WalkToPt((CMovableObj*)pGuard, &ptgPatrol2, 0, &lBefore);
    if (res == MSR_NOPATH) pGuard->Breath(this, 1000, &lBefore);
  }
};