module hunter;



long HuntAnimal(CVillager* self)
{
  TSLPoint ptSelf, ptAnimal;
  CMapObj* pAnimal;
  long hHut = self->m_hWorkingSpot;
  long hAnimal, hPile;

  self->GetPos(&ptSelf);
  hAnimal = FindNearestAnimal(&ptSelf, 600, AE_WILD | AE_HERBIVORE | AE_CARNIVORE);

  if (!hAnimal || !(pAnimal = HMO(hAnimal)))
    return 0;

  while (!IsDead(hAnimal))
  {
    unit::MoveToHandle(self, hAnimal, 400);

    if (!(pAnimal = HMO(hAnimal)))
      return 0;

    //pAnimal->GetPos(&ptAnimal);

    self->Shoot(this, hAnimal /*&ptAnimal*/);
  }

  unit::MoveToHandle(self, hAnimal, 0);
  self->Animate("idle");
  self->m_wCarry = VC_MEAT;

  hPile = GetBestStockpileH(hHut, 500, VC_MEAT, FALSE);
  if (villager::Unload(self, hPile, 0))
    this->Sleep(1000);

  return hAnimal;
};



void main(CVillager* self)
{
  long hHut = self->m_hWorkingSpot;

  while (1)
  {
    TSL3DPoint ptWander;
    long lSafety = 10;

    GetVillagerWanderTarget(self, 500, &ptWander);

    while (lSafety-- && MSR_ARRIVED != unit::StepToPt(self, &ptWander, 0, 5000))
    {
      long hAnimal = HuntAnimal(self);
      if (hAnimal)
        break;
    }
  }
};