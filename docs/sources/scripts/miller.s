module miller;



void main(CVillager* self)
{
  long hMill = self->m_hWorkingSpot;

  while(1)
  {
    long hPile;
    
    villager::GetOutdoors(self);
    hPile = GetBestStockpileH(hMill, 500, VC_SHEAF, TRUE);
    villager::Load(self, hPile, VC_SHEAF, 0);
    //unit::MoveToHandle(self, hMill, 0);
    villager::Unload(self, hMill, GetRangedRnd(3000, 10000));
    self->m_wCarry = VC_FLOUR;
    hPile = GetBestStockpileH(hMill, 500, VC_FLOUR, FALSE);
    villager::Unload(self, hPile, 0);
    self->Animate("idle");
    
    yield;
  }
};
