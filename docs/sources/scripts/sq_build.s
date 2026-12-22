module sq_build;

long g_hTower;

int exit()
{
  CStruct *pTower;
  
  pTower = (CStruct *) HMO(g_hTower);
  if (pTower && pTower->IsEvolving())
    DestroyMOPuff(pTower);
};

int main(CSquad *psq)
{
  CStruct *pTower;
  long lRes, hTower;

  if (!psq) return 0;
  psq->SetEnemy(0);
  psq->SetUnitsScript("u_march");
  hTower = psq->PlaceTower();
  if (!hTower) return 0;
  g_hTower = hTower;
  lRes = psq->MoveTowardsH(this, hTower, 0, 1000, (long *) 0);
  psq->AnimateUnits("chop", 0xffffffff);
  while (1) {
    pTower = (CStruct *) HMO(hTower);
    if (!pTower || !pTower->IsEvolving()) 
      break;
    this->Sleep(1000);
  }
  g_hTower = 0;
  
  return 0;
};