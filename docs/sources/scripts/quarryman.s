module quarryman;



void main(CVillager* self)
{
  long hQuarry = self->m_hWorkingSpot;

  while (1)
  {
    long hPile;
    TSL3DPoint ptSelf, ptWork;
    CMapObj* pQuarry = HMO(hQuarry);

    pQuarry->GetRandomRefPoint("work", &ptWork);
    unit::MoveToPt(self, &ptWork, 0);

    self->GetPos(&ptSelf);

    pQuarry = HMO(hQuarry);
    pQuarry->GetPos(&ptWork);

    ptWork.x = 2 * ptSelf.x - ptWork.x;
    ptWork.y = 2 * ptSelf.y - ptWork.y;

    self->FaceTo(&ptWork);

    self->Animate("mine");

    self->m_wCarry = VC_STONE;
    hPile = GetBestStockpileH(hQuarry, 500, VC_STONE, FALSE);
    villager::Unload(self, hPile, 0);
    self->Animate("idle");

    yield;
  }
};