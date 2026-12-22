module blacksmith;


void main(CVillager* self)
{
  long hForge = self->m_hWorkingSpot;

  while(1)
  {
    long hPile;
    TSL3DPoint ptWork;
    CMapObj* pForge;
    
    villager::GetOutdoors(self);
    hPile = GetBestStockpileH(hForge, 500, VC_IRON, TRUE);
    villager::Load(self, hPile, VC_IRON, 0);

    pForge = HMO(hForge);
    pForge->GetRandomRefPoint("work", &ptWork);
    unit::MoveToPt(self, &ptWork, 0);

    pForge = HMO(hForge);
    pForge->GetPos(&ptWork);
    self->FaceTo(&ptWork);

    self->Animate("forge");

    rnd_switch
    {
    prob 33: self->m_wCarry = VC_SWORD;
    prob 33: self->m_wCarry = VC_SHIELD;
    default: self->m_wCarry = VC_ARMOR;
    }

    hPile = GetBestStockpileH(hForge, 200, self->m_wCarry, FALSE);
    if (!villager::Unload(self, hPile, 0))
      this->Sleep(1000);
    
    yield;
  }
};