module carpenter;



long Work(CVillager* self)
{
  // Just pretend to work - trim away for a while at a suitable position,
  // w/o producing anything:
  long hWork = self->m_hWorkingSpot;
  TSL3DPoint ptWork, ptFace;
  CMapObj* pWork = HMO(hWork);

  if (!GetWorkPos(pWork, "work", &ptWork, &ptFace))
    return 0;

  if (MSR_ARRIVED != unit::MoveToPt(self, &ptWork, 0))
    return 0;

  self->FaceTo(&ptFace);
  self->Animate("trim");

  return 1;
};



long SawPlank(CVillager* self)
{
  long hWork = self->m_hWorkingSpot;
  long hPile;
  TSL3DPoint ptWork, ptFace;
  CMapObj* pWork = HMO(hWork);

  if (!GetWorkPos(HMO(hWork), "saw", &ptWork, &ptFace))
    return 0;
  
  hPile = GetBestStockpileH(hWork, 500, VC_LUMBER, TRUE);
  villager::Load(self, hPile, VC_LUMBER, 0);
  
  if (MSR_ARRIVED != unit::MoveToPt(self, &ptWork, 0)) return 0;
  self->FaceTo(&ptFace);

  self->Animate("saw");

  self->m_wCarry = VC_PLANK;
  hPile = GetBestStockpileH(hWork, 500, VC_PLANK, FALSE);
  return villager::Unload(self, hPile, 0);
};



void main(CVillager* self)
{
  long hWork = self->m_hWorkingSpot;
  long lRes;

  while (1)
  {
    villager::GetOutdoors(self);
    rnd_switch
    {
      prob 50: lRes = Work(self);
      prob 50: lRes = SawPlank(self); // Get a log, saw it, and dump the plank to a stockpile
    }

    //if (lRes)
    //  yield;
    //else
      self->Animate("idle");
  }
};