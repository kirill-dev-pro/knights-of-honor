module stonecutter;



long Work(CVillager* self)
{
  long hWork = self->m_hWorkingSpot;
  TSL3DPoint ptWork, ptFace;
  CMapObj* pWork = HMO(hWork);

  if (!GetWorkPos(pWork, "work", &ptWork, &ptFace))
    return 0;

  if (MSR_ARRIVED != unit::MoveToPt(self, &ptWork, 0))
    AddNotice(MOH(self), "Can't move from here!");
  self->FaceTo(&ptFace);

  self->Animate("hew");

  return 1;
};



long HewStones(CVillager* self)
{
  long hWork = self->m_hWorkingSpot;
  long hPile;
  TSL3DPoint ptWork, ptFace;
  CMapObj* pWork = HMO(hWork);

  if (!GetWorkPos(HMO(hWork), "hew", &ptWork, &ptFace))
    return 0;
  
  hPile = GetBestStockpileH(hWork, 500, VC_STONE, TRUE);
  villager::Load(self, hPile, VC_STONE, 0);
  
  if (MSR_ARRIVED != unit::MoveToPt(self, &ptWork, 0))
    AddNotice(MOH(self), "Can't move from here!");
  self->FaceTo(&ptFace);

  self->Animate("hew_stone");

  self->m_wCarry = VC_STONE;
  hPile = GetBestStockpileH(hWork, 500, VC_STONE, FALSE);
  villager::Unload(self, hPile, 0);
  self->Animate("idle");

  return 1;
};



void main(CVillager* self)
{
  long hWork = self->m_hWorkingSpot;

  while (1)
  {
    villager::GetOutdoors(self);
    rnd_switch
    {
      prob 50: Work(self);      // Hammer away for a while at a 'work' refpoint
      prob 50: HewStones(self); // Get a stone, hew it, and dump it to a stockpile
    }
    yield;
  }
};