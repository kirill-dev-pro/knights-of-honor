module loafer;


byte g_bKeepGoing;
byte g_bInVillage;
byte g_bAtNight;
long g_lPrevious;
long g_hConversation;
long g_hCampFire;
long g_hVillager;


void init()
{
  g_bKeepGoing = 1;
  g_bInVillage = 0;
  g_bAtNight = 0;
  g_lPrevious = 0;
  g_hConversation = 0;
  g_hCampFire = 0;
  g_hVillager = 0;
};



void exit()
{
  if (g_hConversation && g_hVillager)
  {
    CConversation* pConversation = HMO(g_hConversation);
    if (pConversation) pConversation->Remove(g_hVillager);
  }
  if (g_hCampFire && g_hVillager)
  {
    CCampFire* pCampFire = HMO(g_hCampFire);
    if (pCampFire) pCampFire->Remove(g_hVillager);
  }
};



long Wander(CUnit* self, long lRange)
{
  TSL3DPoint ptWanderTarget;
  CVillager* pVillager = (CVillager*)self;

  if (pVillager)
    GetVillagerWanderTarget(pVillager, lRange, &ptWanderTarget);
  else
    GetUnitWanderTarget(self, lRange, &ptWanderTarget);

  return (MSR_ARRIVED == unit::MoveToXY(self, ptWanderTarget.x, ptWanderTarget.y, 0));
};



long JoinConversation(CUnit* pUnit, long hConversation)
{
  CConversation* pConversation = (CConversation*)HMO(hConversation);
  TSLPoint pt;
  byte bThere;
  int i;

  if (!pConversation) return 0;
  if (pConversation->GetCount() > 3) return 0;

  pConversation->Add(MOH(pUnit), &pt);
  
  // Touch g_hConversation only if the function is called in the right module context:
  if (check_module) g_hConversation = hConversation;

  //AddNotice(MOH(pUnit), "Hey, let's talk with these guys.");

  // Walk to there and see if the conversation still exists:
  bThere = (MSR_ARRIVED == unit::Walk(pUnit, pt.x, pt.y, 0, 0, (long*)0));
  if (!(pConversation = (CConversation*)HMO(hConversation))) return 0;
  
  if (bThere)
  {
    // If too many new participants have joined in the meantime, give up:
    if (pConversation->GetCount() > 3)
    {
      pConversation->Remove(MOH(pUnit));
      if (check_module) g_hConversation = 0;
      return 0;
    }

    // Talk:
    ((CMapObj*)pConversation)->GetPos(&pt);
    pUnit->FaceTo(&pt);
    
    for (i = 0; i < 10 && (HMO(hConversation)); i += 2)
    {
      if (((CConversation*)HMO(hConversation))->GetCount() == 1)
        break;

      pUnit->Animate("talk");
    }

    pConversation = (CConversation*)HMO(hConversation);
    if (pConversation) pConversation->Remove(MOH(pUnit));
    if (check_module) g_hConversation = 0;
    return 1;
  }
  else
  {
    pConversation->Remove(MOH(pUnit));
    if (check_module) g_hConversation = 0;
    return 0;
  }
};




long Converse(CUnit* pUnit)
{
  TSLPoint ptPos, ptTarget;
  CConversation* pConversation;
  long hConversation;
  int i;

  pUnit->GetPos(&ptPos);
  pConversation = FindNearestMapObj(&ptPos, 150, "CConversation");
  
  if (!pConversation)
    pConversation = CreateConversation(pUnit, &ptPos, 150);
  
  if (!pConversation) return 0;
  if (pConversation->GetCount() > 3) return 0;

  hConversation = MOH(pConversation);
  return JoinConversation(pUnit, hConversation);
};



long JoinCampFire(CVillager* pVillager, long hCampFire)
{
  CCampFire* pCampFire = (CCampFire*)HMO(hCampFire);
  TSLPoint pt, ptFire;
  byte bThere;
  int i;

  if (!pCampFire) return 0;
  if (pCampFire->GetCount() > 7) return 0;
  pCampFire->Add(MOH(pVillager), &pt);

  // Touch g_hCampFire only if the function is called in the right module context:
  if (check_module) g_hCampFire = hCampFire;

  // Walk to there and see if the activity still continues:
  bThere = (MSR_ARRIVED == unit::Walk(pVillager, pt.x, pt.y, 0, 0, (long*)0));
  pCampFire = (CCampFire*)HMO(hCampFire);

  if (!pCampFire) return 0;
  
  if (bThere)
  {
    // If too many new participants have joined in the meantime, give up:
    if (pCampFire->GetCount() > 7)
      return 0;

    // Face the fireplace:
    ((CMapObj*)pCampFire)->GetPos(&ptFire);
    pVillager->FaceTo(&ptFire);

    if (!(pCampFire = (CCampFire*)HMO(hCampFire))) return 0;
    pCampFire->Arrive(MOH(pVillager));

    // If we are first, light the fire:
    if (pCampFire->GetArrivedCount() < 2)
      pCampFire->SetLit(1);

    // Sit and talk:
    pVillager->Animate("sit");

    if (pCampFire = (CCampFire*)HMO(hCampFire))
    {
      pCampFire->Remove(MOH(pVillager));
      
      // If we are last, extinguish the fire:
      if (!pCampFire->GetCount())
        pCampFire->SetLit(0);
    }
    return 1;
  }
  else
  {
    pCampFire->Remove(MOH(pVillager));
    return 0;
  }
};



long CampFire(CVillager* pVillager)
{
  TSLPoint ptPos, ptTarget;
  CCampFire* pCampFire;
  long hCampFire;
  int i;

  pVillager->GetPos(&ptPos);
  pCampFire = FindNearestMapObj(&ptPos, 400, "CCampFire");
  
  if (!pCampFire)
    pCampFire = CreateCampFire(pVillager, &ptPos, 150);
  
  if (!pCampFire) return 0;
  if (pCampFire->GetCount() > 7) return 0;

  hCampFire = MOH(pCampFire);
  return JoinCampFire(pVillager, hCampFire);
};



void Rest()
{
};



long EnterToilet(CUnit* self, long hToilet, long lTime)
{
  CMapObj* pToilet;
  TSLPoint ptToilet, pt;

  // Go near the toilet:
  if (!(pToilet = HMO(hToilet))) return 0;
  pToilet->GetRandomRefPoint("queue", &pt);
  if (MSR_ARRIVED != unit::Walk(self, pt.x, pt.y, 0, 0, (long*)0)) return 0;

  // If the waiting place (rally) is already occupied, go away, else continue:
  if (!(pToilet = HMO(hToilet))) return 0;
  pToilet->GetRandomRefPoint("rally", &pt);
  if (FindNearestMapObj(&pt, 2, "CUnit")) return 0;

  if (MSR_ARRIVED != unit::Walk(self, pt.x, pt.y, 0, 0, (long*)0)) return 0;

  // If there is somebody in the toilet, wait for a while, then check again.
  // If the second time fails, go away.
  if (!(pToilet = HMO(hToilet))) return 0;
  pToilet->GetRandomRefPoint("entry", &pt);
  if (FindNearestMapObj(&pt, 2, "CUnit"))
    self->Breath(this, GetRangedRnd(3000, 4000), (long*)0);
  if (FindNearestMapObj(&pt, 2, "CUnit"))
    return 0;

  // Enter the toilet:
  return villager::GoInBuilding(self, hToilet, lTime);
};



long Pee(CUnit* pUnit)
{
  TSLPoint ptPos;
  CMapObj* pToilet;

  pUnit->GetPos(&ptPos);
  pToilet = FindNearestMapObjByID(&ptPos, 500, "toilet 1");
  if (!pToilet)
    pToilet = FindNearestMapObjByID(&ptPos, 500, "toilet 2");

  if (pToilet)
  {
    if (EnterToilet(pUnit, MOH(pToilet), GetRangedRnd(4500, 5500)))
      AddNotice(MOH(pUnit), "That was refreshing.");
    return 1;
  }
  else
  {
    // No toilet around; a tree maybe?
    CMapObj* pTree = FindNearestMapObj(&ptPos, 500, "CTree");

    if (pTree)
    {
      TSLPoint ptTree;
      pTree->GetPos(&ptTree);
      
      // We don't want any spectators :)
      if (!FindNearestMapObj(&ptTree, 40, "CUnit"))
      {
        ptTree.y += 5;
        if (MSR_ARRIVED != unit::Walk(pUnit, ptTree.x, ptTree.y + 5, 0, 45, (long*)0))
          return 0;

        if (FindNearestMapObj(&ptTree, 40, "CUnit"))
          return 0;

        if (MSR_ARRIVED != unit::Walk(pUnit, ptTree.x, ptTree.y + 5, 0, 0, (long*)0))
          return 0;

        pUnit->FaceTo(&ptTree);
        pUnit->Breath(this, GetRangedRnd(4500, 5500), (long*)0);
        AddNotice(MOH(pUnit), "That was refreshing.");

        return 1;
      }
    }
  }
  return 0;
};



long VisitNeighbour(CUnit* pUnit)
{
  // Makes the villager/housewife to visit a nearby hovel (random, not the nearest):
  TSLPoint pt;
  CMapObj* pHovel;
  
  pUnit->GetPos(&pt);
  if (!(pHovel = FindRandomCloseObj(&pt, 500, "CHovel", 0, 0))) return 0;
  return villager::GoInBuilding(pUnit, MOH(pHovel), GetRangedRnd(10000, 20000));
};




long GoShopping(CUnit* pUnit)
{
  TSLPoint ptUnit, ptBooth, ptTrader;
  TSLRect rc;
  long hBooth, hTrader;
  CMapObj* pBooth;
  CTrader* pTrader;
  long i;

  pUnit->GetPos(&ptUnit);
  rc.Set(&ptUnit, 1000, 1000);

  //if (hBooth = FindRandomBooth(pUnit->GetRealmID(), &rc))
  pTrader = FindRandomCloseObj(&ptUnit, 1000, "CTrader", 0, 0);
  hTrader = MOH(pTrader);

  if (hTrader)
  {
    // With some probability, the villager will bring his own goods to the trader
    // or will buy a considerable amount of wares and bring them home in a sack.
    CMapObj* pHovel = FindRandomCloseObj(&ptUnit, 500, "CHovel", 0, 0);

    hBooth = pTrader->m_hWorkingSpot;
    pBooth = HMO(hBooth); if (!pBooth) return 0;

    if (pHovel && (CVillager*)pUnit && GetRangedRnd(0, 100) > 66) // Only the villagers can carry things!
    {
      villager::GoInBuilding(pUnit, MOH(pHovel), GetRangedRnd(4000, 6000));
      ((CVillager*)pUnit)->m_wCarry = GetRangedRnd(1, 3);
    }

    // Go near the booth:
    pBooth = HMO(hBooth); if (!pBooth) return 0;
    pBooth->GetRandomRefPoint("touch", &ptBooth);
    unit::MoveToXY(pUnit, ptBooth.x, ptBooth.y, 8);
    if ((CVillager*)pUnit) ((CVillager*)pUnit)->m_wCarry = 0;

    if (!FindNearestHuman(&ptBooth, 4))
    {
      // Speak with the seller, browse the wares:
      pBooth = HMO(hBooth); if (!pBooth) return 0;
      pUnit->FaceTo(&ptBooth);
      pUnit->Animate(UI_IDLE, GetRangedRnd(5000, 8000));

      if (!(pTrader = HMO(hTrader))) return 0;
      pTrader->GetPos(&ptTrader);
      pUnit->FaceTo(&ptTrader);

      pUnit->Animate("talk");
    }

    if (pHovel && (CVillager*)pUnit && GetRangedRnd(0, 100) > 66) // Only the villagers can carry things!
    {
      ((CVillager*)pUnit)->m_wCarry = GetRangedRnd(1, 3);
      villager::GoInBuilding(pUnit, MOH(pHovel), GetRangedRnd(4000, 6000));
      ((CVillager*)pUnit)->m_wCarry = 0;
    }

    return 1;
  }
  else
    return 0;
};



//long HideFromDanger(CUnit* pUnit)
//{
//  long hBuilding = GetHidingPlace(pUnit);
//
//  CMapObj* pDest;
//  TSLPoint pt;
//  byte bArrived;
//
//  if (!hBuilding) return FALSE;
//
//  // Go to the entry point of the building:
//  if (!(pDest = HMO(hBuilding))) return 0;
//  if (!pDest->GetRandomRefPoint("entry", &pt)) return 0;
//  
//  pUnit->StartRunning();
//  bArrived = (MSR_ARRIVED == unit::Walk(pUnit, pt.x, pt.y, 0, 0, (long*)0));
//  pUnit->StopRunning();
//
//  if (!bArrived)
//    return 0;
//
//  // Hide and stay there until the danger goes away:
//  pUnit->Show(0);
//  do { this->Sleep(10000); } while (InDangerZone(pUnit));
//  pUnit->Show(1);
//
//  // Leave the building:
//  if (!(pDest = HMO(hBuilding))) return 0;
//  if (!pDest->GetRandomRefPoint("rally", &pt)) return 0;
//  if (MSR_ARRIVED != unit::Walk(pUnit, pt.x, pt.y, 0, 0, (long*)0)) return 0;
//
//  return TRUE;
//};



long Loiter(CVillager* pVillager, long lPrev)
{
  long lChoice = 0;
//  g_hVillager = MOH(pVillager);
  // Decide how to loiter for this iteration:

  //if (InDangerZone(pVillager))
  //{
  //  if (HideFromDanger(pVillager))
  //    lChoice = 100;
  //}
  //else
    rnd_switch
    {
      prob 5: if (lPrev != 1) { Wander((CUnit*)pVillager, 600); lChoice = 1; }
      prob 10: if (lPrev != 2) if (Converse((CUnit*)pVillager)) lChoice = 2;
      prob 5: if (lPrev != 3) if (VisitNeighbour((CUnit*)pVillager)) lChoice = 3;
      prob 1: if (lPrev != 4) if (Pee((CVillager*)pVillager)) lChoice = 4;
      // TODO: rest/sleep
      prob 10: if (lPrev != 6) if (CampFire(pVillager)) lChoice = 6;
      //prob 5/*0*/: if (lPrev != 7) // Hide in the building we are working at
      //{
      //  long h = pVillager->GetWorkingPlace();
      //  CCastle* pCastle = (CCastle*)HMO(h);
      //  if (h && !pCastle)
      //  {
      //    GoInBuilding((CUnit*)pVillager, h, GetRangedRnd(10000, 20000));
      //    lChoice = 7;
      //  }
      //}
      prob 20: if (lPrev != 8) if (GoShopping((CUnit*)pVillager)) lChoice = 8;

      // TODO: go to the tavern

      default: { Wander(pVillager, 600);
        /*pVillager->Breath(this, 200, plBefore); */lChoice = 1/*20*/; }
    }

  return lChoice;
};



int main(CVillager* pVillager)
{
  g_hVillager = MOH(pVillager);
  
  // There are differences in the loafers' behavior depending on the place they
  // are assigned to (a working zone or a residential zone) and on the time
  // (day or night).

  //if (lBefore) this->Sleep(GetRangedRnd(10, 50));

  while (g_bKeepGoing)
  {
    long lResult = Loiter(pVillager, g_lPrevious);
    if (lResult)
      g_lPrevious = lResult;
    else
      this->Sleep(1000);
  }
};
