module innkeeper;


long UnloadCask(CVillager* self, long hUnloadDest, long lInTime)
{
  CStruct* pStruct = (CStruct*)HMO(hUnloadDest);
  CStockpile* pPile = (CStockpile*)HMO(hUnloadDest);
  TSL3DPoint ptUnloadDest;
  long lRes;

  if (!(pStruct || pPile))
    return FALSE;

  if (pStruct)
   pStruct->GetRandomRefPoint("entry", &ptUnloadDest);
  else if (pPile)
   pPile->GetPos(&ptUnloadDest);

  do
  {
    lRes = unit::StepToPt(self, &ptUnloadDest, 0, GetRangedRnd(4000, 7000));
    if (lRes == MSR_NOPATH)
      return FALSE;
    self->Animate("rest_cask");
  }
  while (lRes != MSR_ARRIVED);

  if (pStruct = (CStruct*)HMO(hUnloadDest))
  {
    // Hide and stay there:
    self->m_wCarry = VC_NONE;
    if (lInTime > 0)
    {
      villager::Enter(self, pStruct);
      this->Sleep(lInTime/*, (long*)0*/);
      villager::GetOutdoors(self);
    }
    return TRUE;
  }
  
  if (pPile = (CStockpile*)HMO(hUnloadDest))
  {
    pPile->Add();
    self->m_wCarry = VC_NONE;
    return TRUE;
  }

  // @@@ Should we create a stockpile here? For now, just hide the cargo:
  self->m_wCarry = VC_NONE;

  return FALSE;  
};



void main(CVillager* self)
{
  long hInn = self->m_hWorkingSpot;
  TSL3DPoint ptWanderTarget; // TODO: This is temporary

  while(1)
  {
    long hPile;
    
    villager::GetOutdoors(self);
    hPile = GetBestStockpileH(hInn, 500, VC_KEG, TRUE);
    villager::Load(self, hPile, VC_KEG, 0);
    villager::Unload(self, hInn, GetRangedRnd(10000, 15000));
    self->Animate("idle");
    
    hPile = GetBestStockpileH(hInn, 500, VC_KEG, TRUE);
    villager::Load(self, hPile, VC_CASK, 0);
    UnloadCask(self, hInn, GetRangedRnd(10000, 15000));

    villager::GetOutdoors(self);
    GetVillagerWanderTarget(self, 600, &ptWanderTarget);
    unit::WalkToPt(self, &ptWanderTarget, 0, (long*)0);
    self->Animate("idle");

    //self->m_wCarry = VC_BREAD;
    //hPile = GetBestStockpileH(hInn, 200, VC_BREAD, FALSE);
    //villager::Unload(self, hPile, 0);
    
    yield;
  }
};