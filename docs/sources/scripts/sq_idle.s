module sq_idle;

CSquad *g_pSquad;

int exit()
{
  //if (g_pSquad)
  //  g_pSquad->SetEnemy(0);
};

int main(CSquad *psq)
{
  long lBefore = 0;
  long bCamp, bStandGround;
  long hEnemy = 0, res;
  long LFETime = 0, lTime, lStandGroundTime;
  TSL3DPoint ptOrg; 
  long hSupport;
  long rSupport;
  
  g_pSquad = psq;
  if (!psq) return 0;
  psq->Get3DPos(&ptOrg);
  lStandGroundTime = GameTime() + 10000; //!!! hardcoded value: stand ground time
  psq->SetUnitsScript("u_march");
  while (1) {
    bStandGround = (psq->m_dwStatusFlags & SQF_STANDGROUND);
    lTime = GameTime();
    if (lTime - LFETime >= 1000) { //!!! hardcoded value: LFE frequency
      long lRange;
      if (psq->m_hTent)
        lRange = 0;
      else if (bStandGround || lTime < lStandGroundTime)
        lRange = psq->FightRange(0);
      else  
        lRange = 0;
      hEnemy = psq->FindEnemy(ptOrg.x, ptOrg.y, lRange);
      LFETime = lTime;
    }  
    psq->SetEnemy(hEnemy);
    hEnemy = psq->ValidateEnemy();
    if (hEnemy && !psq->m_hTent) {
      if (!bStandGround) psq->SetStatusID(SQ_ENGAGING);
      res = psq->MoveTowardsH(this, hEnemy, psq->FightRange(hEnemy), 500, &lBefore);
      if (res == MSR_ARRIVED) {
        /*if (!bStandGround)*/ psq->SetStatusID(SQ_FIGHTING);
        psq->FightEnemy(this);
        this->Sleep(100);
      } else if (res > MSR_ARRIVED)
        this->Sleep(1000);
    } else if (psq->m_hTent) {
      GetHPos(psq->m_hTent, &ptOrg); ptOrg.z = 0;
      if (psq->NearTent()) {
        psq->SetStatusID(SQ_DEPLOYED);
        this->Sleep(1000);
      } else {
        psq->SetStatusID(SQ_CAMPING);
        res = psq->March(this, 1000);
        if (res >= MSR_ARRIVED)
          this->Sleep(1000);
      }  
    } else {
      ///if (bStandGround || psq->NotMoved() < 300000 || psq->EnemyInBigSight())
      //  bCamp = 0;
      //else if (psq->m_hCastle) {
      //  CCastle *pc = (CCastle *) HMO(psq->m_hCastle); // GetCastleIn() ?!?
      //  if (!pc /*|| (pc->m_lDanger <= 0)*/)
      //    bCamp = 1;
      //  else
      //    bCamp = 0;  
      //}
      // else
      //  bCamp = 1;
      
      //if (bCamp)
      //  psq->Camp();
      //else {
        psq->SetStatusID(SQ_IDLE);
        if (!bStandGround) {
          hSupport = psq->GetSupportPos(&ptOrg, &rSupport);
          if (hSupport != 0) {
            res = psq->MoveTowardsH(this, hSupport, rSupport, 500, (long *) 0);
          } else {
            res = psq->MoveTowardsPt(this, &ptOrg, rSupport, 500, (long *) 0);
          }  
          if (res > MSR_ARRIVED) 
            psq->Get3DPos(&ptOrg);
          if (res >= MSR_ARRIVED)
            this->Sleep(1000);
        } else
          this->Sleep(1000);
      //}  
    }  
  }
  return 0;
};
