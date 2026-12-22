module a_outpost_reinforce;


CArmy *wait_for_completion(long hArmy, long hBattle)
{
  CArmy   *pArmy;
  long    lStatus;
  CBattle *pBattle;
  
  do {
    this->Sleep(500);
    
    //Getting the army
    if (pArmy = HMO(hArmy)) 
      lStatus = pArmy->GetStatusID();
      
    //Get battle
    if (hBattle) {
      pBattle = HMO(hBattle);      
      if (!pBattle) 
        break;
    }
      
  }while(pArmy && lStatus != AS_IDLE);
  return pArmy;
};

void main(long hArmy, long hBattle, long hOutpost)
{
  CArmy       *pArmy;
  long        res;
  TSL3DPoint  pt;
  
  pArmy = HMO(hArmy);
  if (!pArmy)
    return;

  //Start action
  pArmy->ExecuteAction(AC_REINFORCE, hBattle);
  
  pArmy = wait_for_completion(hArmy, hBattle);
  if (!pArmy) 
    return;
    
  if (hOutpost && GetHPos(hOutpost, &pt)){
    pArmy->ExecuteAction(AC_WALK, &pt);
    pArmy = wait_for_completion(hArmy, 0);
    if (!pArmy) 
      return;
  }
  
  //Dissappear!
  DestroyMapObj(pArmy);
  return;
};