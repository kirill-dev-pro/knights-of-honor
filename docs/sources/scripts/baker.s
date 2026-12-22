module baker;



void main(CVillager* self)
{
  long hBakery = self->m_hWorkingSpot;

  while(1)
  {
    long hPile;
    
    villager::GetOutdoors(self);
    hPile = GetBestStockpileH(hBakery, 500, VC_FLOUR, TRUE);
    villager::Load(self, hPile, VC_FLOUR, 0);
    //unit::MoveToHandle(self, hMill, 0);
    if (!villager::Unload(self, hBakery, GetRangedRnd(10000, 15000)))
      this->Sleep(1000);
    self->m_wCarry = VC_BREAD;
    hPile = GetBestStockpileH(hBakery, 200, VC_BREAD, FALSE);
    if (!villager::Unload(self, hPile, 0))
      this->Sleep(1000);
    
    yield;
  }
};
