module smelter;



void main(CVillager* self)
{
  long hFurnace = self->m_hWorkingSpot;

  while(1)
  {
    long hPile;
    TSL3DPoint ptWork;
    CMapObj* pFurnace;
    
    villager::GetOutdoors(self);
    hPile = GetBestStockpileH(hFurnace, 500, VC_ORE, TRUE);
    villager::Load(self, hPile, VC_ORE, 0);

    pFurnace = HMO(hFurnace);
    pFurnace->GetRandomRefPoint("work", &ptWork);
    unit::MoveToPt(self, &ptWork, 0);

    pFurnace = HMO(hFurnace);
    pFurnace->GetPos(&ptWork);
    self->FaceTo(&ptWork);

    self->Animate("smelt");

    self->m_wCarry = VC_IRON;
    hPile = GetBestStockpileH(hFurnace, 200, VC_IRON, FALSE);
    villager::Unload(self, hPile, 0);
    self->Animate("idle");
    
    yield;
  }
};