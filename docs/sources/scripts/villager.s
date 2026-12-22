module villager;
//module utils;


void GetOutdoors(CUnit* self)
{
  if (self->m_hHolder)
  {
    CStruct* pHolder = (CStruct*)HMO(self->m_hHolder);
    TSL3DPoint ptRally;
    self->Show(TRUE);

    if (!pHolder->GetRandomRefPoint("rally", &ptRally))
    {
      pHolder->GetRandomRefPoint("entry", &ptRally);
      return;
    }

    unit::WalkToPt(self, &ptRally, 0, (long*)0);
  }
};



void Enter(CUnit* self, CMapObj* pBuilding)
{
  self->Show(0);
  self->m_hHolder = MOH(pBuilding);
};



long GoInBuilding(CUnit* self, long hBuilding, long lTime)
{
  CMapObj* pDest;
  TSLPoint pt;

  // Go to the entry point of the building:
  if (!(pDest = HMO(hBuilding))) return 0;
  if (!pDest->GetRandomRefPoint("entry", &pt)) return 0;
  if (MSR_ARRIVED != unit::MoveToXY(self, pt.x, pt.y, 0)) return 0;

  // Hide, stay there, leave:
  if (!(pDest = HMO(hBuilding))) return 0;
  Enter(self, pDest);
  self->Breath(this, lTime, (long*)0);
  GetOutdoors(self);

  return 1;
};



long Load(CVillager* self, long hLoadSource, word wCargo, long lInTime)
{
  CStruct* pStruct = (CStruct*)HMO(hLoadSource);
  CStockpile* pPile = (CStockpile*)HMO(hLoadSource);
  TSL3DPoint ptLoadSource;

  if (!(pStruct || pPile))
    return FALSE;

  if (pStruct)
    pStruct->GetRandomRefPoint("entry", &ptLoadSource);
  else if (pPile)
    pPile->GetPos(&ptLoadSource);

  if (MSR_ARRIVED != unit::WalkToPt(self, &ptLoadSource, 0, (long*)0))
   return FALSE;

  if (pStruct = (CStruct*)HMO(hLoadSource))
  {
    self->m_wCarry = wCargo;
    if (lInTime > 0)
    {
      Enter(self, pStruct);
      this->Sleep(lInTime/*, (long*)0*/);
      GetOutdoors(self);
    }
    return TRUE;
  }
  
  if ((pPile = (CStockpile*)HMO(hLoadSource)) && pPile->Remove())
  {
    self->m_wCarry = wCargo;
    return TRUE;
  }

  return FALSE;
};



long Unload(CVillager* self, long hUnloadDest, long lInTime)
{
  CStruct* pStruct = (CStruct*)HMO(hUnloadDest);
  CStockpile* pPile = (CStockpile*)HMO(hUnloadDest);
  TSL3DPoint ptUnloadDest;

  if (!(pStruct || pPile))
    return FALSE;

  if (pStruct)
   pStruct->GetRandomRefPoint("entry", &ptUnloadDest);
  else if (pPile)
   pPile->GetPos(&ptUnloadDest);

  if (MSR_ARRIVED != unit::WalkToPt(self, &ptUnloadDest, 0, (long*)0))
   return FALSE;

  if (pStruct = (CStruct*)HMO(hUnloadDest))
  {
    // Hide and stay there:
    self->m_wCarry = VC_NONE;
    if (lInTime > 0)
    {
      Enter(self, pStruct);
      this->Sleep(lInTime/*, (long*)0*/);
      GetOutdoors(self);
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

/*
long Bring(CVillager* pVillager, long hSource, long hDest, word wCargo, long *plBefore)
{
  TSL3DPoint pt;
  CMapObj* pSource = HMO(hSource);
  CMapObj* pDest = HMO(hDest);
  CStockpile* pSrcStock = (CStockpile*)HMO(hSource); // 0 - the source isn't a pile
  CStockpile* pDstStock = (CStockpile*)HMO(hDest);   // 0 - the dest. isn't a pile

  if (!hSource || !hDest || !pSource && !pSrcStock || !pDest && !pDstStock)
    return FALSE;

  //if (pSrcStock) pSrcStock->Lock();
  //if (pDstStock) pDstStock->Lock();

  // Get the position of the source:
  if (pSrcStock)
    pSrcStock->Get3DPos(&pt);
  else
    GetRandomRefPoint3D(HMO(hSource), "entry", &pt);

  // Try to walk to the source:
  if (MSR_ARRIVED != unit::Walk(pVillager, pt.x, pt.y, pt.z, 0, plBefore))
  //{
    //pSrcStock = (CStockpile*)HMO(hSource); if (pSrcStock) pSrcStock->Release();
    //pDstStock = (CStockpile*)HMO(hDest);   if (pDstStock) pDstStock->Release();
    return FALSE;
  //};

  // Try to get the cargo (if from a stockpile, the stockpile diminishes):
  if (pSrcStock = (CStockpile*)HMO(hSource))
  {
    if (pSrcStock->m_wAmount)
    {
      pSrcStock->Remove();
      //pSrcStock->Release();
      pVillager->m_wCarry = wCargo;
    }
    else
      return FALSE;
  }
  else if (pSource = HMO(hSource))
    pVillager->m_wCarry = wCargo;
  else
    return FALSE;


  // Get the position of the destination:
  if (pDstStock = (CStockpile*)HMO(hDest))
    pDstStock->Get3DPos(&pt);
  else
  {
    if (pDest = (HMO(hDest)))
      GetRandomRefPoint(HMO(hDest), "entry", &pt);
    else
      return FALSE;
  }

  // Try to walk to the destination:
  if (MSR_ARRIVED != unit::Walk(pVillager, pt.x, pt.y, pt.z, 0, plBefore))
  {
    pVillager->m_wCarry = 0;
    //pDstStock = (CStockpile*)HMO(hDest); if (pDstStock) pDstStock->Release();
    return FALSE;
  }
  
  // Put the cargo down:
  pVillager->m_wCarry = 0;
  if (pDstStock = (CStockpile*)HMO(hDest))
  //{
    pDstStock->Add();
    //pDstStock->Release();
  //}

  return TRUE;
};
*/

/*
long BringPts(CVillager* pVillager, TSL3DPoint* pptSource, TSL3DPoint* pptDest,
              word wCargo, long *plBefore)
{
  long lResult;

  if (MSR_ARRIVED !=
      unit::Walk(pVillager, pptSource->x, pptSource->y, pptSource->z, 0, plBefore))
    return FALSE;

  pVillager->m_wCarry = wCargo;

  lResult = (MSR_ARRIVED !=
             unit::Walk(pVillager, pptDest->x, pptDest->y, pptDest->z, 0, plBefore));

  pVillager->m_wCarry = 0;

  return lResult;
};



////////////////////////////////////////////////////////////////////////////////
// Behavior primitives:
////////////////////////////////////////////////////////////////////////////////

long WorkOnce(CVillager* pVillager, long lAnimation, long lSound, long lTime,
              TSL3DPoint* pptPos, TSLPoint* pptFacing, long* plBefore)
{
  TSLPoint pt;

  // Go to the position (there shouldn't be another worker there):
  if (MSR_ARRIVED != unit::Walk(pVillager, pptPos->x, pptPos->y, pptPos->z, 0, plBefore))
    return FALSE;

  pVillager->GetGPos(&pt);
  if (FindRandomRealObjEx(&pt, 1, "CVillager", (char*)0, (CRealObj*)pVillager))
    return FALSE;

  // Face the proper direction:
  pVillager->FaceTo(pptFacing);

  // Animate:
  ZoneStartWork(pVillager);
  pVillager->AnimateSnd(this, lAnimation, lSound, lTime, plBefore);
  ZoneEndWork(pVillager);

  return TRUE;
};



long ProduceOnce(CVillager* pVillager, word wCargo, long lAnimation, long lSound, long lTime,
                 TSL3DPoint* pptPos, TSLPoint* pptFacing,
                 long* plBefore)
{
  long hPile;
  CStockpile* pPile;
  TSL3DPoint pt;

  // Go and work at the given spot:
  if (!WorkOnce(pVillager, lAnimation, lSound, lTime, pptPos, pptFacing, plBefore))
    return FALSE;

  // Find or create a stockpile of the cargo and add to it:
  hPile = GetStockpile2(pptPos, 30, wCargo);
  pPile = (CStockpile*)HMO(hPile);
  if (pPile) pPile->Add();
};



long GatherOnce(CVillager* pVillager, word wCargo, TSLRect* prcArea, long hStoragePlace,
                long* plBefore)
{
  // Find stockpiles of a given cargo in a given rectangle and carry resources
  // from them to a designated storehouse:

  long hPile = FindStockpileInRect2(prcArea, wCargo);

  if (!hPile)
    return FALSE; 
  else
    return Bring(pVillager, hPile, hStoragePlace, wCargo, plBefore);
};



////////////////////////////////////////////////////////////////////////////////
// Repetitive behaviors:
////////////////////////////////////////////////////////////////////////////////

long Carry(CVillager* pVillager, long* plBefore)
{
  // Find a source and a destination building in the zone we work in
  // and carry the cargo between them:
  
  long hSource;
  long hDestination;
  word wCargo = 0;

  wCargo = GetZoneCarryCargo(pVillager);

  if (*plBefore) this->Sleep(GetRangedRnd(10, 50));

  while (!MustQuit())
  {
    TSL3DPoint ptSource;
    TSL3DPoint ptDest;

    if (InDangerZone(pVillager))
      v_idle::HideFromDanger(pVillager, plBefore);

    GetZoneBringPos(pVillager, &ptSource, &ptDest);

    if (ptSource.x != ptDest.x || ptSource.y != ptDest.y)
      BringPts(pVillager, &ptSource, &ptDest, wCargo, plBefore);

    yield;
  }
};



long Work(CVillager* pVillager, long* plBefore)
{
  long lAnimation, lSound = 0, lTime = -20;
  TSL3DPoint ptPos, ptFacing;
  char* pcSoundID = (char*)0;

  lAnimation = GetZoneWorkAnimation(pVillager);
  lSound = GetZoneWorkSound(pVillager);

  if (*plBefore) this->Sleep(GetRangedRnd(10, 50));

  // Repeat indefinitely long WorkOnce at different places in the zone:
  while (!MustQuit())
  {
    if (InDangerZone(pVillager))
      v_idle::HideFromDanger(pVillager, plBefore);

    GetZoneWorkPos(pVillager, &ptPos, &ptFacing);
    WorkOnce(pVillager, lAnimation, lSound, lTime, &ptPos, &ptFacing, plBefore);
    pVillager->Breath(this, 5000, plBefore);
  }
};



long Produce(CVillager* pVillager, long* plBefore)
{
  // Repeat indefinitely long ProduceOnce at different places in the zone:
  word wCargo;
  long lAnimation, lSound, lTime = -20;
  TSL3DPoint ptPos, ptFacing;

  wCargo = GetZoneProdCargo(pVillager);
  lAnimation = GetZoneProdAnimation(pVillager);
  lSound = GetZoneProdSound(pVillager);

  if (*plBefore) this->Sleep(GetRangedRnd(10, 50));

  while (!MustQuit())
  {
    if (InDangerZone(pVillager))
      v_idle::HideFromDanger(pVillager, plBefore);

    GetZoneProdPos(pVillager, &ptPos, &ptFacing);
    if (!ProduceOnce(pVillager, wCargo, lAnimation, lSound, lTime, &ptPos, &ptFacing, plBefore))
      pVillager->Breath(this, 1000, plBefore);
    else
      yield;
  }
};



long Gather(CVillager* pVillager, long* plBefore)
{
  // Repeat indefinitely long GatherOnce, collecting the resources produced in the zone
  // and bringing them to a storehouse:
  TSLRect rcZone;
  long hStorehouse;
  word wCargo;

  if (!GetWorkingZoneRect(pVillager, &rcZone)) assert(0, "Villager not in a zone!");
  wCargo = GetZoneProdCargo(pVillager);
  hStorehouse = pVillager->GetWorkingPlace();

  if (*plBefore) this->Sleep(GetRangedRnd(10, 50));

  while (!MustQuit())
  {
    if (InDangerZone(pVillager))
      v_idle::HideFromDanger(pVillager, plBefore);

    if (!GatherOnce(pVillager, wCargo, &rcZone, hStorehouse, plBefore))
      //v_idle::Loiter(pVillager, 0, plBefore);
      pVillager->Breath(this, 1000, plBefore);
    else
      yield;
  }
};



////////////////////////////////////////////////////////////////////////////////
// Combined/alternative behaviors:
////////////////////////////////////////////////////////////////////////////////

long ProduceGather(CVillager* pVillager, long lBefore)
{
  // This is used in the iron mine:
  switch (GetRangedRnd(1, 3))
  {
  case 1: Gather(pVillager, &lBefore);
  case 2: Produce(pVillager, &lBefore);
  case 3: Work(pVillager, &lBefore);
  }
};




long WorkCarry(CVillager* pVillager, long lBefore)
{
  // This is used in the iron mine:
  switch (GetRangedRnd(1, 2))
  {
  case 1: Carry(pVillager, &lBefore);
  case 2: Work(pVillager, &lBefore);
  }
};



long WorkLoiter(CVillager* pVillager, long lBefore)
{
  long lAnimation, lSound = 0, lTime = -20;
  TSL3DPoint ptPos, ptFacing;
  char* pcSoundID = (char*)0;

  lAnimation = GetZoneWorkAnimation(pVillager);
  lSound = GetZoneWorkSound(pVillager);

  if (lBefore) this->Sleep(GetRangedRnd(10, 50));

  // Repeat indefinitely long WorkOnce at different places in the zone:
  while (!MustQuit())
  {
    if (InDangerZone(pVillager))
      v_idle::HideFromDanger(pVillager, &lBefore);

    GetZoneWorkPos(pVillager, &ptPos, &ptFacing);
    WorkOnce(pVillager, lAnimation, lSound, lTime, &ptPos, &ptFacing, &lBefore);
    while (!v_idle::Loiter(pVillager, 0, &lBefore)) yield;
  }
};



long Miller(CVillager* pVillager, long lBefore)
{
  if (lBefore) this->Sleep(GetRangedRnd(10, 50));

  while (!MustQuit())
  {
    if (InDangerZone(pVillager))
      v_idle::HideFromDanger(pVillager, &lBefore);

    if (!Bring(
      pVillager,
      pVillager->GetWorkingPlace(), // From the windmill
      pVillager->GetWorkingSpot(),  // to the farm
      VC_SACK, &lBefore))           // bring sacks with (presumably) flour
      AddNotice(ROH(pVillager), "Hey, where's the farm?");

    while (!v_idle::Loiter(pVillager, 0, &lBefore)) yield;
  }
};



long Housewife(CUnit* pHousewife, long hHovel)
{
  long lBefore = 0;
  //long hHovel;
  TSLPoint ptEntry;

  //pHousewife->GetGPos(&ptEntry);
  //hHovel = ROH(FindNearestRealObj(&ptEntry, 100, "CHovel", 0));

  while (!MustQuit())
  {
    if (InDangerZone(pHousewife))
      v_idle::HideFromDanger(pHousewife, &lBefore);
    else
    {
      rnd_switch
      {
      prob 5:
        {
          // Sweep around the yard of the hovel (UI_ENDPUSHUPS is used for the sweeping animation):
          long i;

          for (i = 0; i < 3; i++)
          {
            TSLPoint ptSweep;
            CRealObj* pHovel = HMO(hHovel);

            GetRandomRefPoint(pHovel, "sweep", &ptSweep);
            if (MSR_ARRIVED == unit::Walk(pHousewife, ptSweep.x, ptSweep.y, 0, 0, &lBefore))
              pHousewife->Animate(this, UI_ENDPUSHUPS, -GetRangedRnd(5, 10), &lBefore);
          }
        }
      prob 5: v_idle::VisitNeighbour(pHousewife, &lBefore);
      prob 5: v_idle::GoShopping(pHousewife, &lBefore);
      prob 10: v_idle::Converse(pHousewife, &lBefore);
      default: v_idle::HideInABuilding(pHousewife, hHovel, GetRangedRnd(15000, 20000), &lBefore);
      }
    }
    yield;
  }
};
*/
