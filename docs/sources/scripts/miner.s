module miner;



long RefineOre(CVillager* self, TSLPoint* pptWork)
{
  CStruct* pFoundry = FindNearestMapObjByID(pptWork, 1000, "foundry");
  TSL3DPoint ptWork;
  byte bResult;

  if (!pFoundry || !pFoundry->GetRandomRefPoint("refine", &ptWork))
    bResult = FALSE;
  else if (MSR_ARRIVED != unit::MoveToPt(self, &ptWork, 0))
    bResult = FALSE;
  else
  {
    self->m_wCarry = VC_NONE;
    self->Breath(this, GetRangedRnd(10000, 15000), (long*)0);
    bResult = TRUE;
  }

  self->m_wCarry = VC_ORE;

  return bResult;
};



void main(CVillager* self)
{
  long hElevator = self->m_hWorkingSpot;

  this->Sleep(GetRangedRnd(0, 10000));

  while(1)
  {
    long hPile;
    TSL3DPoint ptWork;
    CElevator* pElevator = (CElevator*)(HMO(hElevator));
    
    pElevator->GetPos(&ptWork);

    villager::GetOutdoors(self);

    // While the elevator is up and there is ore on it, carry ore to the consumers:
    while ((pElevator = (CElevator*)(HMO(hElevator)))->IsReady())
    {
      CStockpile* pPile;
      
      hPile = pElevator->m_hStockpile;
      pPile = (CStockpile*)(HMO(hPile));

      if (!pPile || !pPile->GetAmount())
        pElevator->StartDigging(TRUE);
      else
      {
        villager::Load(self, hPile, VC_RAW_ORE, 0);

        RefineOre(self, &ptWork);

        hPile = GetBestStockpileH(hElevator, 600, VC_ORE, FALSE);
        villager::Unload(self, hPile, 0);
        self->Animate("idle");
      }
      yield;
    }

    self->Breath(this, 10000, (long*)0);
   
    yield;
  }
};