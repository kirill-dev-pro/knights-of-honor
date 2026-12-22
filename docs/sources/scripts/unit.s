module unit;

int WalkToPt(CMovableObj *pObj, TSL3DPoint* ppt, long nDist, long *plBefore)
{
  long lCollisions = 0;

  while (666) {
    long res; res = pObj->MoveTowardsPt(this, ppt, nDist, 0, plBefore);

    if (res == MSR_COLLIDED) {
      lCollisions = lCollisions + 1;
      if (lCollisions > 4)
        if (!pObj->ResolveCollision())
          this->Sleep(100); //((CUnit *) pObj)->Taunt(this);
    } else
      lCollisions = 0;

    if (res >= MSR_ARRIVED)
      return res;
  }

  return 0;
};



int Walk(CMovableObj *pObj, long x, long y, long z, long nDist, long *plBefore)
{
  TSL3DPoint pt; pt.x = x; pt.y = y; pt.z = z;
  return WalkToPt(pObj, &pt, nDist, plBefore);
};



int StepToPt(CUnit *pu, TSL3DPoint *ppt, long nDist, dword dwTime)
{
  long lCollisions = 0;
  dword dwTimeSum = 0;
  
  while (TRUE)
  {
    long res;
    dword dwTimeDelta;
    
    dwTimeDelta = GameTime();
    res = pu->MoveTowardsPt(this, ppt, nDist, dwTime, (long *) 0);
    dwTimeDelta = GameTime() - dwTimeDelta;

    dwTimeSum += dwTimeDelta;
    if (dwTimeSum >= dwTime)
      return res;
    else
      dwTime -= dwTimeDelta;

    if (res == MSR_COLLIDED)
    {
      lCollisions = lCollisions + 1;
      if (lCollisions > 4)
        if (!pu->ResolveCollision())
          this->Sleep(100);
    }
    else
      lCollisions = 0;

    if (res >= MSR_ARRIVED) {
      //if (dwTime > 0)
      //  this->Sleep(dwTime);
      return res;
    }  
  }

  return 0;
};



int StepToXY(CUnit *pu, long x, long y, long nDist, dword dwTime)
{
  TSL3DPoint pt; pt.x = x; pt.y = y;
  return StepToPt(pu, &pt, nDist, dwTime);
};



int MoveToPt(CUnit *pu, TSL3DPoint *ppt, long nDist)
{
  long lCollisions = 0;
  while (666) {
    long res; res = pu->MoveTowardsPt(this, ppt, nDist, 0, (long *) 0);

    if (res == MSR_COLLIDED) {
      lCollisions = lCollisions + 1;
      if (lCollisions > 4)
        if (!pu->ResolveCollision())
          this->Sleep(100); //pu->Taunt(this);
    } else
      lCollisions = 0;

    if (res >= MSR_ARRIVED)
      return res;
  }

  return 0;
};



int MoveToXY(CUnit *pu, long x, long y, long nDist)
{
  TSL3DPoint pt; pt.x = x; pt.y = y;
  return MoveToPt(pu, &pt, nDist);
};



int MoveToHandle(CUnit *pu, long h, long nDist)
{
  //CMapObj* pMO = HMO(h);
  //TSL3DPoint pt;
  //pMO->GetPos(&pt);
  //return MoveToPt(pu, &pt, nDist);
  
  long lCollisions = 0;
  while (666) {
    long res; res = pu->MoveTowardsH(this, h, nDist, 0, (long *) 0);

    if (res == MSR_COLLIDED) {
      lCollisions = lCollisions + 1;
      if (lCollisions > 4)
        if (!pu->ResolveCollision())
          this->Sleep(100); //pu->Taunt(this);
    } else
      lCollisions = 0;

    if (res >= MSR_ARRIVED)
      return res;
  }

  return 0;
  
};
