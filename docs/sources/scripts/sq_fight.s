module sq_fight;

CSquad *g_pSquad;

int exit()
{
  //if (g_pSquad)
  //  g_pSquad->SetEnemy(0);
};

int main(CSquad *psq)
{
  long lBefore = 0;
  long hPrimaryEnemy, hEnemy, res;
  g_pSquad = psq;
  if (!psq) return 0;
  hPrimaryEnemy = psq->GetEnemy();
  psq->SetUnitsScript("u_march");
  while (1) {
    if (hPrimaryEnemy) if (!HMO(hPrimaryEnemy))
      hPrimaryEnemy = 0;
    if (hPrimaryEnemy)
      hEnemy = hPrimaryEnemy;
    else
      hEnemy = psq->FindEnemy(0);
    psq->SetEnemy(hEnemy);
    hEnemy = psq->ValidateEnemy();
    if (hEnemy) {
      psq->SetStatusID(SQ_ENGAGING);// AddNotice(ROH(psq), "Engaging enemy...");
      res = psq->MoveTowardsH(this, hEnemy, psq->FightRange(hEnemy), 200, &lBefore);
      if (res == MSR_ARRIVED) {
        psq->SetStatusID(SQ_FIGHTING);// AddNotice(ROH(psq), "Fighting enemy...");
        if (psq->FightEnemy(this))
          return 0;
      }  
      if (res >= MSR_ARRIVED)
        this->Sleep(200);
    } else
      return 0;
  }
  return 0;
};
