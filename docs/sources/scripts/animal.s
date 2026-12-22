module animal;



CUnit* FindHumanOrCarnivore(TSLPoint* pptSelf, long lRange)
{
  long hCarnivore = FindNearestAnimal(pptSelf, lRange, AE_WILD | AE_TAME | AE_CARNIVORE);

  if (hCarnivore)
    return (CUnit*)HMO(hCarnivore);
  else
    return FindNearestHuman(pptSelf, lRange);
};



void Graze(CHerdAnimal* self)
{
  // Choose a duration, lower head, eat, raise head. Performs herd alert checks.
  dword dwEatTime = GetRangedRnd(8000, 15000);
  dword dwCycles = dwEatTime / 200;
  dword i;
  TSLPoint ptSelf;
  CHerd* pHerd;

  self->GetPos(&ptSelf);

  for (i = 0; i < dwCycles; i++)
  {
    self->Animate("graze", 200);
    //if (FindHumanOrCarnivore(&ptSelf, 400))
    //  break;
    if (self->m_hHerd && (pHerd = HMO(self->m_hHerd)) && pHerd->m_bAlert)
      break;
  }
};



long Shuffle(CHerdAnimal *self)
{
//  long nCase;
//  long nCurrX, nCurrY, nDestX, nDestY;
  CHerd* pHerd = (CHerd*)HMO(self->m_hHerd);//self->GetHerd();
  TSLPoint ptSelf;
  TSLPoint ptHerd;
  TSLRect rcSelf;
  TSLRect rcHerd;

  pHerd->GetPos(&ptHerd);
  rcHerd.Set(&ptHerd, 50, 50);

  // Decide where to go:
  self->GetPos(&ptSelf);       // The animal is here;
  rcSelf.Set(&ptSelf, 10, 10);  // Do not walk too much...

// MAGE: If we get stranded, run and catch up with the herd!
  if (ptSelf.IsInRect(&rcHerd))
    rcHerd.DoIntersect(&rcSelf); // And don't get too far from the herd

  // Walk around a little:
  if (self && GetRandomPassablePoint(self->GetMap(), &rcHerd, &ptSelf))
    unit::MoveToXY(self, ptSelf.x, ptSelf.y, 0);
};



long DrinkWater(CHerdAnimal *self)
{
  TSLPoint ptSelf, ptWater;

  self->GetPos(&ptSelf);
  
  if (FindNearestWater(&ptSelf, 500, &ptWater) && unit::MoveToXY(self, ptWater.x, ptWater.y, 30))
  {
    //self->SetPos(ptWater.x, ptWater.y);
    //AddNotice(MOH(self), "Drinking water...");
    Graze(self); // MAGE: Maybe later we will have another animation for drinking water
    unit::MoveToXY(self, ptSelf.x, ptSelf.y, 0);
    return 1;
  }
  return 0;
};



//void LoneHerbivore(CUnit* self)
//{
//  // A lone herbivore just wanders around, grazes and once in a while checks for the proximity 
//  // of a human or a predator. If one is detected, the herbivore runs away from it.
//  CUnit* pEnemy;
//  TSL3DPoint ptDest;
//  TSLPoint ptSelf, ptEnemy;
//  long lBefore = 0;
//  byte btAlert = 0;
//
//  return 0; // Currently there are no animals using this script!!!
//
//  while (TRUE)
//  {
//    // Graze for a while:
//    Graze(self);
//    
//    // If there is a human or a predator around, run away:
//    self->GetPos(&ptSelf);
//    pEnemy = FindHumanOrCarnivore(&ptSelf, 400);
//
//    if (pEnemy)
//    {
//      self->StartRunning();
//      GetRetreatPosition(self, pEnemy, 500, &ptDest);
//    }
//    else
//    {
//      self->StopRunning();
//      rnd_if (5)
//      {
//        ptDest.x = ptSelf.x + GetRangedRnd(-50, 50);
//        ptDest.y = ptSelf.y + GetRangedRnd(-50, 50);
//        ptDest.z = 0;
//        unit::MoveToPt(self, &ptDest, 0);
//      }
//    }
//  }
//};



void DeerHerd(CHerd* self)
{
  CUnit* pEnemy;
  TSLPoint ptSelf, ptEnemy;
  TSL3DPoint ptDest;

  return;

  while (TRUE)
  {
    this->Sleep(1000);

    //if (!self->m_bAlert)
    //  continue;

    // If one of the animals has detected an enemy, the entire herd is alarmed.
    // The herd object checks the alarm - if it's true, it stays in an alerted state.
    // If the herd object does not detect an enemy, the alert state is turned off.
    self->GetPos(&ptSelf);
    pEnemy = FindHumanOrCarnivore(&ptSelf, 400);

    if (pEnemy)
    {
      self->StartRunning();
      GetRetreatPosition(self, pEnemy, 500, &ptDest);
      unit::StepToPt(self, &ptDest, 0, 1000);
    }
    else
    {
      self->StopRunning();
      self->m_bAlert = FALSE;
    }
  }
};




void HerdHerbivore(CHerdAnimal* self)
{
  // A herd herbivore wanders around, staying around the others from the same herd, 
  // grazes and once in a while checks for the proximity of a human or a predator.
  // If one is detected, the herd is alarmed and all its members run away.
  
  CUnit* pEnemy;
  TSL3DPoint ptDest;
  TSLPoint ptSelf, ptEnemy, ptHerd, ptDelta;
  CHerd* pHerd = 0;
  long lBefore = 0;
  long lWaterCounter = 0;
  dword dwTime;

  return;

  // If we are not attached to a herd, stick to the closest one. If it's too far away, create
  // a new one:
  // MAGE: AttachToHerd();
  pHerd = HMO(self->m_hHerd);
  if (!pHerd)
  {
    self->GetPos(&ptSelf);
    pHerd = FindNearestMapObjByID(&ptSelf, 200, "deerherd");
    if (!pHerd)
      pHerd = SpawnMapObj(&ptSelf, "CUnitDef", "deerherd");
    self->m_hHerd = MOH(pHerd);
  }

  // Update our delta coordinates in respect to the herd:
  pHerd->GetPos(&ptHerd);
  ptDelta.x = ptSelf.x - ptHerd.x;
  ptDelta.y = ptSelf.y - ptHerd.y;

  self->Animate(UI_IDLE, GetRangedRnd(0, 5000));

  while (TRUE)
  {
    self->GetPos(&ptSelf);

    pHerd = HMO(self->m_hHerd);
    pHerd->GetPos(&ptHerd);

    if (!pHerd->m_bAlert)
    {
      // Look around; if there is a human or a predator around, alert the herd:
//      rnd_if (50)
//        self->Animate(this, UI_IDLE1, -GetRangedRnd(1, 2), (long*)0);

      pEnemy = FindHumanOrCarnivore(&ptSelf, 300);
      pHerd = HMO(self->m_hHerd);
      if (pEnemy && !pHerd->m_bAlert)
      {
        pHerd->m_bAlert = 1;
        this->Sleep(500 /*1000 + GetRangedRnd(0, 1000)*/);
      }
    }

    // If the herd is in an alerted state, run with it:
    pHerd = HMO(self->m_hHerd);
    if (pHerd->m_bAlert)
    {
      pHerd->GetPos(&ptHerd);
      ptDest.x = ptHerd.x + ptDelta.x;
      ptDest.y = ptHerd.y + ptDelta.y;
      //AddNotice(MOH(self), "BAAA!!!");
      dwTime = GameTime();
      unit::StepToXY(self, ptDest.x, ptDest.y, 0, 1000);

      dwTime = GameTime() - dwTime;

      yield;
      continue;
    }
    
    // Update our delta coordinates in respect to the herd:
    ptDelta.x = ptSelf.x - ptHerd.x;
    ptDelta.y = ptSelf.y - ptHerd.y;

    // Graze for a while (try to drink water now and then):
    if (lWaterCounter++ % 5)
      Graze(self);
    else
      if (!DrinkWater(self))
        Graze(self);

    Shuffle((CHerdAnimal*)self);
  }
};



void Carnivore(CUnit* self)
{
  // A carnivore wanders, avoids humans and attacks herbivores. It performs checks more
  // often than the latter, to have good chances to catch them.

  // MAGE: pVictim should be hVictim - it may die before the predator catches it

  CUnit* pVictim = 0;
  long hVictim = 0;
  CUnit* pHuman = 0;
  TSL3DPoint ptSelf, ptDest;
  TSLPoint ptVictim, ptEnemy;
  long lBefore = 0;
  byte bAlert = 0;

  while (TRUE)
  {
    // If not chasing or fleeing, rest for a while:
    if (!bAlert)
      self->Breath(this, GetRangedRnd(900, 1100), &lBefore);
    
    // If there is a wild herbivore around, chase it:
    self->GetPos(&ptSelf);
    pVictim = (CUnit*)FindNearestMapObjByID(&ptSelf, 500, "deer");
    pHuman = FindNearestHuman(&ptSelf, 500);

    if (pHuman)
    {
      dword dwDelta = GameTime();
      bAlert = 1;
      self->StartRunning();
      GetRetreatPosition(self, pHuman, 550, &ptDest);
      unit::StepToPt(self, &ptDest, 0, 200);
      if ((dwDelta = GameTime() - dwDelta) < 200)
        this->Sleep(200 - dwDelta);
    }
    else
      if (pVictim)
      {
        bAlert = 1;
        hVictim = MOH(pVictim);
        self->StartRunning();
        pVictim->GetPos(&ptVictim);
        if (MSR_ARRIVED == unit::StepToXY(self, ptVictim.x, ptVictim.y, 5, 200))
        {
          pVictim = HMO(hVictim);
          if (pVictim)
          {
            // MAGE: Attack animation sync sucks!!!
            //self->Animate(this, UI_ENDPUSHUPS, -1, (long*)0);
            //pVictim = HMO(hVictim);
            if (!IsDead(hVictim)) // It may be killed already by another attacker
              pVictim->Die(); 
            //self->Animate(this, UI_ENDPUSHUPS, 150, (long*)0);
            //self->Animate(this, UI_PUSHUP, GetRangedRnd(15000, 20000), (long*)0);
            self->StopRunning();
          }
        }
        yield;
      }
      else
      {
        bAlert = 0;
        self->StopRunning();
        rnd_if (80)
        {
          ptDest.x = ptSelf.x + GetRangedRnd(-50, 50);
          ptDest.y = ptSelf.y + GetRangedRnd(-50, 50);
          ptDest.z = 0;
          unit::MoveToPt(self, &ptDest, 0);
        }
      }
  }
};